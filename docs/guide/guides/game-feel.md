# Game feel

Make a hit felt: the picture shakes, the world holds for a moment, the thing hit is
squashed, sparks fly, the sound climbs with each hit in a row, and a phone buzzes. Each is
one call. This page gives all six to a small game.

::: assumes
A game with a script ([Your first game](../start/first-game.md)).
:::

## One function for a hit

In the [Keep up sample](../../examples/keep-up/game.toml) you press as the ball falls to
strike it up again. Five strikes in a row are a win, and a ball on the floor ends the row.
Everything a hit does is in one place:

::: include examples/keep-up/keep_up.luau#hit

| What is felt | The call | What it needs |
| --- | --- | --- |
| The picture shakes and settles | `set(camera, "Shake", "trauma", 0.3)`: 0.3 is a knock, 1 a blast | A `Shake` on the camera |
| The world holds for a moment | `physics.pause(true)`, and `physics.pause(false)` a few steps later | Bodies or movers |
| Squash and stretch | `tween` on `Scale`, from the squashed size back to 1 | A `Scale` on what is drawn |
| Sparks | `emit(ball, 12)` | An `Emitter` on the thing |
| A sound that climbs | `sound.play` with a `pitch` that grows with the row | A file under `sounds` |
| A buzz in the hand | `haptic.play("light")` | Nothing |

One number, `how`, sets the strength of the first four. Keep it small for what happens every
second (0.3 for a strike) and large for what ends a run (0.8 for a fall), so that the large
one still stands out.

## Hold the world for a few steps

A hold is counted in steps, so a recording replays it. The sample holds 3 steps for a
strike and 7 for a fall:

::: include examples/keep-up/keep_up.luau#step

While physics is held no body and no mover moves. Scripts, the interface and tweens go on,
so the squash plays while the ball hangs in the air. A game that moves its things itself,
with no bodies, skips its own movement while `state.held` is over 0.

## Squash the picture, not the body

A collider is as large as its thing's `Scale` makes it, so squashing the ball itself would
change what it hits. In the sample the ball is a body, and what you see is a thing under
it with the `Scale` (`Parent = { of = "ball" }`). The ease `"out_back"` goes a little past
the size it ends at and comes back, so the ball looks like rubber.

## Which buzz

| Kind | For |
| --- | --- |
| `"light"` | A pickup, a bounce, a button: what happens often |
| `"medium"` | A hit given or taken |
| `"heavy"` | A blast, a fall, the end of a run |
| `"success"`, `"warning"`, `"error"` | A win, time running out, a move that is not allowed |

Of several asked for in one step only the strongest is felt, the last in this table.

Online, say whose hand it is, or every phone in the game buzzes:
`haptic.play("medium", { player = p })`.

In an app nothing buzzes where the phone's owner turned haptics off. On a web page that has
not been shown, so give your settings screen a switch of its own, and keep it in a save:

```lua
function on_scene(name)
    local kept = save.get("settings")
    if kept then haptic.on(kept.haptics) end
end

local function switch()
    haptic.on(not haptic.on())
    save.set("settings", { haptics = haptic.on() })
end
```

In a game played with others, what a player chose in the menu is lost when the match
starts, and a switch turned in the match is turned for every player. Sound volumes are the
same.

On a computer nothing buzzes. `frost dev` prints a line for each, and a headless run counts
them:

```sh
frost run --headless --steps 460 --sounds game.toml
```

```text
haptics: 6 (light 4, heavy 1, success 1)
```

To feel it, play the game on your own phone, an iPhone or an Android one:

```sh
frost export ios game.toml --out build --device --play
frost export android game.toml --out build --play
```

## What a recording holds

The shake, the hold, the squash and the sparks are part of the game: a recorded run plays
them again exactly, and adding one to a finished game changes its checksum. The sound and
the buzz are output only: adding them to a finished game moves no checksum (but for a
sound's `vary`, which draws from the game's random numbers). If the project records its
scripts' `work`, run `frost test --write` once, since the new calls are counted in it.

Every field and call is in the reference: [sound and haptics](../../reference/sound.md),
[animation](../../reference/animation.md), [particles](../../reference/particles.md) and
[drawing](../../reference/drawing.md).
