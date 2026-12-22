# Interface

Build menus, buttons, sliders and a HUD without writing layout code. They are things in
the scene, like everything else:

- A thing with a `Node` is a box; boxes sit in boxes.
- The engine lays them out and works them from your input actions. A script reads which
  control was used in that same step.
- Which control has the focus is part of the game's state, so a recorded run replays a
  menu as it was used.

Every field is in the [interface reference](../../reference/ui.md).

@@demo:scrap-touch@@

![Caravan's HUD in the dunes: the objective across the top, the guard's health at the bottom left and four abilities at the bottom, all UI entities over the 3D world](../../media/caravan/hud_warden.jpg)

That is [Caravan](../showcase.md#caravan)'s interface, made of the nodes this page describes. The
sample below is the smallest menu, to copy:

![The menu-ui sample at step 120](../../examples/menu-ui/shots/menu.png)

That frame is the [menu-ui sample](../../examples/menu-ui/game.toml): a stack of a
button, a slider, a choice and a toggle, a health bar that drains, and a line cut short
with `...`. Its project file says which actions drive the interface and its design height:

::: include examples/menu-ui/game.toml

## Boxes and where they go

The menu, with no `Transform` saying where anything is:

::: include examples/menu-ui/menu.toml

- A node's box has its middle on its `Transform` and is `w` by `h`; its `Rect` or
  `Sprite` is drawn that size. Write the size once, in `Node`.
- A node with a `Text` and no size is as big as its words; a `Stack` or `Grid` with none
  is as big as what is shown in it.
- A node goes where the `Stack` or `Grid` it is in puts it (by `order`, lower first: give
  each one), else where its `Anchor` says, else where its `Transform` is. A node in
  nothing is anchored to the frame: `Anchor = { x = 1, y = 1, dx = -6, dy = -6 }` is six
  units in from the top-right corner.
- `stretch_x` and `stretch_y` make a node as wide or as tall as what it is in.
- Give interface things `Screen`, so the camera does not move them.
- `set(find("pause"), "Node", "shown", true)` shows a menu and everything in it.

## Controls

| On a node | Is used by | Sends |
| --- | --- | --- |
| `Button = { event = "play" }` | accept, or a click | its event |
| `Slider = { value, min, max, step, fill }` | left and right, or a drag | its event with the new value |
| `Choice = { options = "LOW\|MEDIUM\|HIGH" }` | accept, left and right | its event with the new index; writes the option into its text |
| `Toggle = { on, mark }` | accept, or a click | its event with whether it is on |
| `Bar = { value, fill }` | nobody: a script sets `value` | nothing |

A script that sets a `value`, an `index` or an `on` itself sends nothing. A node's states:

| Field | Does |
| --- | --- |
| `locked = true` | Takes the focus and refuses to be used (`ui_locked` is sent instead) |
| `off` | An `off` button is not there at all |
| `modal = true` | Makes a shown node the only one that can be used |
| `back = "closed"` | On a menu, sends that event when the back action is used anywhere in it |

The sample's script reads what was used:

::: include examples/menu-ui/menu.luau
::: include examples/menu-ui-cs/menu.cs

## Focus

`[ui]` names the actions:

| Key | The action that |
| --- | --- |
| `x`, `y` | Moves the focus (and a slider) |
| `accept` | Uses the node with the focus |
| `back` | Goes back |
| `press` | Is the pointer's button |
| `start` | (a node, not an action) Gets the focus when a menu opens, unless a node of it had it last |

How the focus moves:

- One node has the focus. A direction moves it to the nearest one that way, round a
  stack's ends and along a grid's rows.
- Where the rules guess wrong, a node names its neighbour with `up`, `down`, `left` or
  `right`.
- When a menu opens, the focus goes to the node that last had it, else the `[ui]` `start`
  node.
- `ui.focus(entity)` gives it to a node.

`[ui.theme]` colours a usable node by its state: `normal`, `focus`, `pressed`, `off`,
`locked`.

> **Note.** A pointer press that began on a shown node is the interface's: scripts read
> the `press` action as 0 until it is let go, so a click on a button never fires the
> game's gun too.

## A design height

`[ui] fit = 180` lays the interface out in units of a frame 180 high and draws it at the
frame's real height. The sample's frame is 360 high, so every node and text is drawn at
twice its size; a frame of another height draws the same layout larger or smaller.

- Everything with `Screen` follows it, in 2D and in 3D, and the pointer finds nodes in the
  same units.
- Left out, the interface is laid out in pixels.
- `frame.size()` still says the frame's pixels.

## How a box looks

A node's `Rect` is a flat box until it says otherwise: `Corners` rounds it, `Border`
draws a line inside its edge, `Halo` casts a soft shadow, a glow, a shadow inside it or a
focus ring, and `Gradient` fills it from its colour to another. Each is a component of its
own, so a box takes only what it needs, and all four are drawn together by one shape,
smooth at any size with no blur pass: a HUD of 200 such boxes is a handful of draws. A
`Sprite` in one piece takes `Corners`, `Border` and `Halo` too (a rounded picture), and a
view (`Scroll`) with `Corners` cuts what scrolls in it at its rounded corners.

```toml
[apply]
Node = { parent = "buttons", w = 104, h = 30 }
Rect = { color = 0xf7b955 }
Gradient = { to = 0xe5782e }
Corners = { r = 10 }
Border = { color = 0xffd690, alpha = 0.8 }
Halo = { y = -3, blur = 10, alpha = 0.5, ring_color = 0xf2c46b }
Button = { event = "apply" }
```

| Setting | Default | Does |
| --- | --- | --- |
| `Corners.r` | 4 | Every corner's radius; `tl`, `tr`, `br`, `bl` each a corner's own (-1: `r`) |
| `Border.width`, `color`, `alpha` | 1, white, 1 | A line inside the edge, following the corners |
| `Halo.x`, `y`, `blur`, `spread` | 0, -2, 8, 0 | A shadow's offset, softness and growth; `x` and `y` 0 is a glow |
| `Halo.color`, `alpha` | black, 0.5 | The shadow's colour and strength; `alpha` 0 is none |
| `Halo.inset` | false | The shadow inside the box, over its fill: a well |
| `Halo.ring_width`, `ring_color`, `ring_alpha` | 0, white, 1 | A sharp ring outside the edge: give the focused node a width (`fixtures/uilook`'s script sets it on `ui_moved`) |
| `Gradient.to`, `via`, `alpha`, `angle` | black, none, 1, 270 | From `Rect.color` through `via` to `to`; the angle anticlockwise from the right, 270 top to bottom |

A script changes any of them each step (a focus ring's width, a shadow's alpha) and
nothing is made again for it. `fixtures/uilook` is a HUD, a settings panel and an
inventory drawn with all of them.

> **Limit.** One `Halo` a node: one shadow and one ring. Nothing behind a panel is
> blurred (a frosted glass backdrop needs a pass that reads the frame, not built). A
> gradient is a line of two or three colours, not a circle. A rounded view cuts with one
> radius, `Corners.r`.

## Glass

A box with `Backdrop` is frosted glass: what is drawn under it, the 3D scene and the lower
layers, shows through its fill blurred and a little more vivid. The fill decides the tint:
`Rect.alpha` makes the fill alone see-through, without fading the box's border, its halo or
the things on it, so a sheet of white at a tenth is pale glass and black at two fifths is
dark glass that keeps white words readable over anything. `Border.light` draws the line of
light along the top edge that makes glass read as glass. One blurred copy of the frame
serves every glass box, taken under the lowest layer a scene puts a `Backdrop` on, in whole
levels: the same bytes natively and in both browsers.

```toml
[panel]
Rect = { w = 250, h = 250, color = 0xffffff, alpha = 0.1, layer = 10 }
Corners = { r = 22 }
Border = { color = 0xffffff, alpha = 0.28, light = 0.55 }
Halo = { y = -10, blur = 30, alpha = 0.4 }
Backdrop = { blur = 16, saturate = 1.6 }
```

| Setting | Default | Does |
| --- | --- | --- |
| `Backdrop.blur` | 12 | How soft what shows through is, about the blur's radius in world units; the strongest of a frame's glass sets it for all |
| `Backdrop.saturate` | 1.4 | How vivid what shows through is: 1 as it is, 0 grey |
| `Rect.alpha` | 1 | The fill's own alpha: 0.1 a pale sheet; fades nothing else |
| `Border.light` | 0 | A line of white along the inside of the top edge, this strong |
| `Gradient.radial`, `x`, `y`, `r` | false, 0.5, 0.5, 1 | Round a point (from the left and the bottom, in parts of the box) out to `r` of the way to the furthest corner: a glow behind the interface with `Blend = { add = 1 }` |

`fixtures/glass` is a glass interface over a moving 3D scene, and `flat.toml` the same over a
2D one.

> **Limit.** Glass shows what is under the lowest glass layer: glass on a higher layer
> does not blur glass below it, and a scene must give a thing a `Backdrop` for a game to
> have the blur (a script that makes the first glass later draws it as its fill alone).
> One blur strength a frame. On a phone's lowest tier, draw the same boxes without
> `Backdrop`: they are then their tinted fill alone.

## Text

The built-in font is 5 by 8 pixels a glyph, printable ASCII, `size` a whole number, so
every font pixel is a sharp square.

| Write | Does |
| --- | --- |
| `align` | Says where `Transform.x` is along a line |
| `Shadow` | Draws a copy under it |
| `Wrap = { w = 150 }` | Starts new lines before a word that would pass the width |
| `Wrap = { w = 150, ellipsis = true }` | Cuts each line to the width with `...` instead, as the sample's news line does |

`ui.measure("PLAY")` is how wide and tall a text is drawn, in design units at size 1
(the sample prints 23: four letters of six font pixels, less the last gap). Give it a
style name to measure a text in that style.

A game's own fonts are text styles under `[fonts]`: a size in pixels and one or more
TrueType or OpenType files.

- Each character is drawn from the first file that has it, so a second file adds an
  alphabet the first lacks.
- A text is written in a style with `Font = { style = "body" }` beside it.
- Letters keep their own widths and kerning, and each glyph stands on whole pixels.
- A style with `field` drawn larger than its size (a `[ui] fit`, a phone) keeps its glyphs
  as many times finer, so a small style stays whole and evenly set at three times its size.

> **Not yet.** Joining scripts (Arabic, Devanagari), right-to-left lines, colour emoji,
> combining marks, and text outlines.

> **Warning.** Fonts are the game's own files: never load one from a player or a server.

## Checks

```sh
frost check game.toml
frost test game.toml
```

Over the protocol, `ui.tree` reads the laid-out tree (each node's box, in design units)
and `ui.focus` moves the focus: what an agent uses to see a menu without a picture.
