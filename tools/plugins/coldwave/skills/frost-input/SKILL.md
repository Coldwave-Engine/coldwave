---
name: frost-input
description: Use when binding keyboard, mouse, touch or gamepad, reading actions or for multiplayer.
---

# input

Use when binding keyboard, mouse, touch or gamepad, reading actions or for multiplayer.

| In a script | Does |
| --- | --- |
| `input.get("action", player?)` | A player's value for an action this step: an axis -1 to 1, a button 0 or 1. Players count from 0; left out, 0. The order before, `input.get("action", player)`, works for one more release with a warning (W0314) |
| `input.held("action", player?)` | Whether a player holds a button action (its value above one half); the player as for `input.get` |
| `input.just_pressed("action", player?)`, `input.just_released("action", player?)` | True only on the step a button action goes down (or up): held now and not the step before. Recorded input, so a replay agrees; player defaults to 0 |
| `input.capture(player, on?)` | Asks for a player's pointer to be captured (hidden and held, its motion read as `MouseDeltaX`/`MouseDeltaY`), or let go with `false`. The ask is world state, in the checksum; the device may refuse. Online each machine holds its own player's |
| `input.captured(player)` | Whether the device holds the pointer captured, as asked and granted: recorded input. A web page grants it at once when asked just after a press (a START button), else at the next press on the canvas; Escape or a lost focus lets it go; a touch screen never grants it, and a pad needs none: turn a camera by the mouse's motion (which a finger's drag is too) and the stick whenever the game plays, and ask this only to pause. Online every machine reads the same of each player |
| `input.person(player)` | Whether a person plays this player. Over a network it is false for a seat nobody has, or whose person went: play it with a bot of your own, which stops the step a person takes it. Alone it is true for player 0 and each player the project binds a key, a finger or the pointer to. Recorded input, the same on every machine |
| `input.keys("action", player?)` | List of unique key/pad control names bound to the action for the last-used device; player defaults to 0. Before input, keyboard/pointer. Empty if unbound on that device; unknown actions are errors. Device changes are recorded and restored. Network play uses keyboard labels on all peers |
| `net.host()`, `net.join(address)`, `net.cancel()`, `net.state()`, `net.player()` | A menu's requests to play over a network, done after the step, and where it stands: in a room of the project's relay (`net.join("K7MX2Q")`, `net.state().room`; `net.join()` any with a seat, outside a browser only one at most four seconds old), or at a machine's IP:PORT. Refused once the game plays with others. See `[net]` in `frost reference project` |
| `net.window()` | The project's `[net] window` (0 with no `[net]`): after this many steps nothing is taken back, so what must be said once on a screen waits for it: keep the step it happened at, act when `now - then == net.window()`. The same on every machine and in a replay; answers while the game plays with others too |

### Input

A script reads actions, never a device: `input.get("move_x")`. The project file says
which keys drive which action (`[input.keys]`); a recording, a test or a protocol client
drives the same actions, so the game cannot tell them from a hand.

The pointer (a mouse, or a finger on a touch screen) is actions too. Its buttons are
keys, bound like any key, and a finger is `"MouseLeft"`: `fire = ["Space", "MouseLeft"]`.
Its place goes to the two actions the project names with `pointer` under `[input]`, each
-1 to 1 across the frame. In frame units, the units of an entity with `Screen`:

[Read example 1](examples.md#example-1).

On a touch screen a game can follow two thumbs at once: each finger slot under
`[input] fingers` is a part of the frame, and a finger that comes down in it drives that
slot's three actions (its place and its press) until it lifts. They are read like any
actions: `input.get("move_x")`, `input.get("move")`.

The pointer's motion is four more axes, each by its name alone and with no end (an action
bound to one is not held to -1 to 1): `"MouseWheel"` and `"MouseWheelX"` are the wheel's
notches this step, away from the person and to the right (a line is a notch, a page 3,
and a touchpad's or a browser's pixels a notch every 100); `"MouseDeltaX"` and
`"MouseDeltaY"` are how far the pointer moved this step in the frame's pixels, right and
up, also outside the frame. While the pointer is captured (`input.capture`) they are the
mouse's own motion, so a drag never stops at the window's edge. A stick is a rate and
the mouse a distance, so bind each to an action of its own (`look_mouse = ["MouseDeltaX"]`,
`look_pad = ["PadRightX"]`) and add them in the script, the pixels times a factor and the
stick times degrees a second; bound to one action they are summed, not held to -1 to 1:

[Read example 2](examples.md#example-2).

A gamepad is bound in the same table: a button is a key, and a stick is an axis by its
name alone, with a dead centre. The project file's `[input.keys]` lists every name:

[Read example 3](examples.md#example-3).

In a game for several players (`[input] players`, `[net]`) every machine plays the whole
world, and shows the part that is for its own player. `For = { player = 1 }` on a thing
shows it, and all that is under it, to player 1 alone, and `For = { except = 1 }` to everyone
but player 1. So each player has a camera and a HUD of their own, no script asks whose
machine it is on, and the checksums agree:

[Read example 4](examples.md#example-4).

A player looks through the camera `For` them, else through the first one that is for
everyone. A name over a head (`Anchor.to`) is where one camera sees that head, so each player
who reads it has a node of their own; one that several are shown is placed for player 0. A
player's input uses the buttons `For` them, with a focus of their own (a `For` on the button itself tells a script whose
the event's `entity` is); what several are shown answers player 0, as `ui.focused()` does. A
program alone shows player 0, and `--player 1` on `frost dev`, `frost run --headless --shot`
and `frost film` shows player 1.

[Read example 5](examples.md#example-5).

[Read example 6](examples.md#example-6).

[Read example 7](examples.md#example-7).

[Read example 8](examples.md#example-8).

[Read example 9](examples.md#example-9).

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `For` | `player` | whole number | -1 | The one player it is shown to, from 0; -1: everyone |
| `For` | `except` | whole number | -1 | With no `player`: the one player it is not shown to (the body their camera is in) |
| `MouseLook` | `right` | text | `""` | The action that turns it right (E0617 if the game has none such) |
| `MouseLook` | `up` | text | `""` | The one that turns it up |
| `MouseLook` | `right_degrees` | number | 0.1 | Degrees for 1 of `right`; less than 0 turns left |
| `MouseLook` | `up_degrees` | number | 0.1 | Degrees for 1 of `up`; less than 0 turns down |
| `MouseLook` | `lowest` | number | -89 | The least pitch the script allows, degrees |
| `MouseLook` | `highest` | number | 89 | The most |
| `MouseLook` | `around` | text | `""` | The thing it goes round, by name; empty: turns on the spot |
| `MouseLook` | `height` | number | 0 | Metres above that thing's place it goes round |
| `MouseLook` | `walls` | whole number | 65535 | Collider layers it stays in front of as it goes round |
| `MouseLook` | `on` | true or false | true | False while the script does not turn it by the look |

