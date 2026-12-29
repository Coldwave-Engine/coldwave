# Input

Bind keys, gamepads, the mouse and touch to your game once, and your scripts never need
to know which one the player is using.

- A script reads actions, never a device.
- The project file names the actions and says which keys, pad buttons, sticks, pointer and
  fingers drive them.
- A recording, a test and a protocol client drive the same actions, so the game cannot
  tell them from a hand. That is what lets a run [replay](../concepts/runs.md).

Every key name and option is in the [input reference](../../reference/input.md).

@@demo:scrap-touch@@

## The sample

The [controls sample](../../examples/controls/game.toml) is one square to walk and jump,
a ring that follows the pointer, and a hint that names the jump key:

::: include examples/controls/game.toml

::: include examples/controls/controls.luau
::: include examples/controls-cs/controls.cs

## Actions and keys

`[input] actions` names what a script reads. `[input.keys]` binds each one:

- A key name alone is a button for player 0: 1 while it is down. `input.held("jump")`
  says whether it is held; `input.get("jump")` reads its value.
- A table with `negative` and `positive` is an axis: -1 to 1. `input.get("move_x")`.
- A list binds several keys, pads or players to one action; an axis is the sum of its
  bindings, held to -1 to 1.
- `player = 1` in a binding gives it to the second player, so two people can share one
  keyboard (`[input] players` says how many play).

Keys are named by what a US keyboard prints on them: `"A"` to `"Z"`, `"0"` to `"9"`,
`"Space"`, `"Enter"`, `"Tab"`, `"Escape"`, `"Left"`, `"Right"`, `"Up"`, `"Down"`, and the
pointer's buttons `"MouseLeft"`, `"MouseRight"`, `"MouseMiddle"`. The modifiers are
`"ShiftLeft"`, `"ControlLeft"`, `"AltLeft"` and their `Right` twins.

## Gamepads

A pad is bound in the same table:

| Pad part | Bound as | Names |
| --- | --- | --- |
| Buttons | Keys | `"PadA"` at the bottom, `"PadB"`, `"PadX"`, `"PadY"`, the shoulders, the d-pad `"PadUp"` to `"PadRight"`, `"PadStart"`, `"PadSelect"`, the sticks pressed |
| Sticks | Axes, by name alone, right and up as 1, with a dead centre | `"PadLeftX"`, `"PadLeftY"`, `"PadRightX"`, `"PadRightY"` |

- A player's pad is the one with the player's number, and keeps it while it is plugged
  in.
- An exported player reads pads only when its game binds one, so a game with none ships
  no pad code.

## The pointer

The mouse, or a finger on a touch screen, is two actions the project names with
`pointer = { x = "aim_x", y = "aim_y" }`:

- each is -1 at the frame's left or bottom edge and 1 at its right or top;
- in frame units that is `(x + 1) / 2 * width`, as the sample does with `frame.size()`;
- its buttons are keys; a finger is `"MouseLeft"`.

## Mouse look

For a first-person or a free camera, bind the mouse's motion and hold the pointer.
`"MouseDeltaX"` and `"MouseDeltaY"` are how far it moved this step, in the frame's pixels,
right and up, with no end; `input.capture(0, true)` asks for the pointer to be hidden and
held (`false` lets it go, for a menu), and `input.captured(0)` says whether it is. Both
are recorded, so a replay looks where the person looked:

```lua
-- [input.keys] look_x = "MouseDeltaX"  look_y = "MouseDeltaY"  turn_x = "PadRightX"
input.capture(0, state.playing)
if state.playing then
    state.yaw -= input.get("look_x") * 0.11 -- degrees a pixel
end
state.yaw -= input.get("turn_x") * 170 * dt -- the stick is a rate, degrees a second
```

A desktop holds the pointer at once, while the window has the focus. A browser holds it
only in answer to a press: asked just after one (a START button), at once, else at the
next click or key. Escape lets it go there, and `input.captured` reads false from the
next step, which is how a game knows to pause. A touch screen never holds it, and a finger dragged there
is the mouse's motion all the same: so turn the camera whenever the game plays, not only while
the pointer is `captured`.
`fixtures/orbit` turns a camera this way while the right button is held.

## Fingers

`[input] fingers` gives a touch screen up to eight slots, each a region of the frame (in
the pointer's units, the whole frame 2 by 2) and its actions. A finger that comes down in
a free slot's region drives that slot until it lifts, wherever it goes:

- a slot with `x`, `y`, `press` and `stick` is a thumb stick: `x` and `y` are how far the
  thumb is from where it came down;
- a slot with `press` alone is a button.

| Slot key | Does |
| --- | --- |
| `shown = true` | Draws the control (a disc with its `label`, or a stick's ring and knob) over the game inside the screen's safe area |
| `while_hidden`, `while_shown` | Tie a slot to whether an interface node is shown, as Embers does with its title panel |

A shown control is the player's picture only: no thing, no checksum, no shot.

## Showing the right key

`input.keys("jump")` lists the names of the keys bound to an action on the device the
player used last: the keyboard's (`Space`) until a pad is used, then the pad's (`PadA`).
The sample writes it into its hint. Which device was last used is recorded, so a replay
shows the same hint.

## Recordings

`[input] recording` is a list of stretches, each holding some actions at values for some
steps; an action left out is at rest.

- `input.history` over the protocol returns a played session in exactly this form.
- A long one goes in a file of its own (`recording = "run.toml"`).
- A recording also says the frame it was made in when that is not `[window] size`, so a
  game that fills a phone's screen replays at that shape.

## Away and back

`events("away")` and `events("back")` (C# `Events.Read`) tell a game its window lost the
focus or was hidden, or the phone sent the app to the background, and when it returns.

- They are input like a key: kept in a recording (`[input] activity`), so a run that went
  away and came back replays the same.
- They change nothing by themselves: a game that wants to pause, or to show its menu, does
  it when it hears them.

## Checks

```sh
frost check game.toml
frost test game.toml
```

Over the protocol, `input.set {player, action, value}` holds an action and `game.step`
steps on it: how an agent plays a game by hand, with the same result as a person at the
keys.
