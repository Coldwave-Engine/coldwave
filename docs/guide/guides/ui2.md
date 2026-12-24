# Interface in TSX

Write a game's menus and HUD as Preact components in TSX, styled with Tailwind classes.
`frost` compiles each screen into the engine's interface nodes and its logic when the game
loads, and the engine runs that logic, in a game in Luau or in C#: no JavaScript and no
script ships for it, and what a component remembers is kept in the world,
so a recorded run replays a menu and a snapshot puts it back. Everything this page does
not list is refused with an error that names the nearest thing that works.

::: assumes
A game made with `frost new` ([Your first game](../start/first-game.md)) and the
[interface](ui.md) page's idea of nodes, focus and actions.
:::

> **Note.** This is the first version. It lays out with the engine's stacks, grids and
> anchors, so only the flexbox that maps onto them exactly is taken; text is the
> engine's text styles. Each limit is listed under [What is refused](#what-is-refused):
> read it first.

## What it is, and what it is not

- **It is** Preact's component model (function components, props, `useState`,
  `useEffect`, `useMemo`), TypeScript syntax, and Tailwind's class names, read by the
  engine's own compiler.
- **It is not the DOM.** There is no `document`, no `window`, no `fetch`. Code that
  assumes a browser does not compile. `setTimeout` is there, and counts the game's steps.
- **No npm packages.** Only `preact`, `preact/hooks`, `frost` and `frost/components`
  can be imported. No UI library is promised to work, and none is installed.
- **One theme file, no other CSS.** Styling is classes on elements. The one CSS file
  is the theme, an `@theme` block of colours, fonts and spacing
  ([The theme](#5-the-theme)): no selectors, no rules.

## 1. What the game needs

A screen is one `.tsx` file under `ui/`. A scene shows it by including it, as it
includes a shared scene. The things a screen reads (`hero`, `settings`) are things of
the game, named in a scene, with components the project declares. This is a whole
game's files besides the screens:

```toml
# game.toml
title = "Ice Run"
scene = "title.toml"
scenes = ["level1.toml", "shop.toml"]
scripts = ["main.luau"]

[window]
size = [640, 360]

[ui]
fit = 180                 # the design height: the frame is 180 units high

[components]
Health = { value = 100.0, max = 100.0 }
Wallet = { coins = 0 }
Settings = { music = 0.8, shake = true }

[input]
actions = ["pause"]

[input.keys]
pause = ["P", "PadStart"]
```

```toml
# title.toml: the title scene shows the menu
include = ["ui/menu.tsx", "things.toml"]

# level1.toml: the level shows the HUD
include = ["ui/hud.tsx", "things.toml"]

# shop.toml
include = ["ui/shop.tsx", "things.toml"]

# things.toml: what the screens read, in every scene
[hero]
Health = {}
Wallet = { coins = 40 }

[settings]
Settings = {}
```

- **Components.** `[components]` declares the game's own: a name and its fields with
  their defaults (`100.0` a number, `0` a whole number, `true` true or false, `""` a
  string). `frost/components` has each of them, and the engine's.
- **Named things.** A table in a scene (`[hero]`) is a thing with that name;
  `useField("hero", ...)` reads it.
- **Focus needs nothing.** With no `x`, `y`, `accept` or `back` under `[ui]`, a game
  with screens gets four actions of its own, `ui_x`, `ui_y`, `ui_accept` and `ui_back`:
  the arrow keys, a gamepad's D-pad and left stick move the focus, Enter, Space and the
  pad's A use it, Escape and the pad's B go back. It also gets `ui_prev` and `ui_next`
  (Q and E, and the pad's L1 and R1) for tabs. Name your own actions under `[ui]` only
  to drive the focus with other keys. Tab does not move the focus yet.
- **Do not write** `[ui] start` or `[ui.theme]` in a game with screens: the focus starts
  on `autoFocus`, and colours come from classes.

| Key under `[ui]` | Default | What it is |
| --- | --- | --- |
| `fit` | none: pixels | The design height. Numbers in classes (`p-2`, `w-[110]`) are in these units |
| `x`, `y`, `accept`, `back`, `press` | `ui_x`, `ui_y`, `ui_accept`, `ui_back`, none | The input actions that drive the focus; `press` is the pointer's button |

**The frame in units.** The frame is `fit` units high, and as wide as the window's
shape makes it: at `fit = 180` a 16:9 window is 320 units wide, a 4:3 one 240. Place
things by the frame's edges and middle (`right-2`, `left-1/2 -translate-x-1/2`), never by
a width you assume.

**Screens and scenes.**

- **A screen is mounted while its scene is.** It starts when a scene that includes it
  starts, with fresh state, and is unmounted when another scene replaces it.
- **Going from screen to screen is going from scene to scene**:
  `scene.load("shop.toml")`, from a screen or from a game script. Within a screen,
  panels and dialogs open and close with state (`hidden`, `{open && ...}`,
  `<dialog open>`).
- **Screens in one scene talk by events**: one calls `send("pause")`, another hears it
  with `useEvent("pause", ...)`.

## 2. Write a screen

```tsx
// ui/menu.tsx
import { useState } from "preact/hooks";
import { scene } from "frost";
import "./theme.css";

export default function Menu() {
  const [open, setOpen] = useState(true);
  return (
    <div hidden={!open}
         className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-1 p-2 bg-panel">
      <h1 className="text-accent text-lg">ICE RUN</h1>
      <button autoFocus className="w-[110] h-[20] bg-ink text-paper focus:bg-accent focus:text-ink"
              onClick={() => { setOpen(false); scene.load("level1.toml"); }}>
        PLAY
      </button>
    </div>
  );
}
```

Run it with `frost dev game.toml`. Save the file and the screen changes in place: the
compiled script is swapped like any script, the world and what each component
remembers kept. `frost check game.toml` lists every error in every screen with its
file, line and column.

## 3. Elements

Each element becomes one interface node (an entity with `Node`, `Screen` and
`Transform`), and sometimes one more inside it, named below.

| Element | Becomes | Notes |
| --- | --- | --- |
| `div` | a box: `Node`, and a `Stack`, `Grid`, `Anchor`, `Rect` or `Scroll` as its classes say | See [Layout](#4-layout) for what its children do |
| `span`, `p`, `h1`, `h2`, `h3` | a `Text` node, as big as its words unless given a size | Children are text and `{expressions}`: `{quest}` writes a string, `{coins}` a number. The built-in font has every printable ASCII character, lower case too |
| `label` | a box laid out as a row (`flex-row`), for a control with its words | Or a text node when it holds only text |
| `button` | `Button`; its words are its `Text` | `onClick`, `disabled`, `autoFocus`. As big as its words and its padding (`p-2`, `px-3`), or its `w-` and `h-` |
| `img` | `Sprite` with `image` from `src` | Needs `w-` and `h-`. `src` is a path from the project file's folder, or an expression (`src={card.picture}`) naming a picture the project lists under `images`. `object-cover` fills the box with the middle of the picture, cut to its shape; `rounded-*` and `border` cut and edge it; `mix-blend-plus-lighter` adds its light (a soft glow behind the interface) |
| `input type="range"` | `Slider`, and a fill node inside it | `min`, `max`, `step`, `value`, `onChange`. The fill's colour is `accent-*` |
| `input type="checkbox"` | `Toggle`, and a mark node inside it | `checked`, `onChange`. The mark's colour is `accent-*` |
| `select` with `option`s | `Choice`; it shows the chosen option's words | `value`, `onChange`. Each `option` has a `value` (a string, a number or true or false, all of one kind) and words |
| `progress` | `Bar`, and a fill node inside it | `value`, `max`. The fill's colour is `accent-*` |
| `dialog` | a box with `modal = true`, laid out as a `div`, in the flow or `absolute` | `open` shows it (closed, it is hidden and takes no room); `onCancel` runs on the back action anywhere in it; `backdrop:bg-black/50` dims the frame behind it |
| `<>...</>` | nothing: its children go to the element it is in | |

### Attributes

| Attribute | On | Default | Does |
| --- | --- | --- | --- |
| `className` | any | `""` | Classes, below. A string, a `const` string, a `?:` between strings, or a template string of those (`` `w-4 ${low ? "bg-bad" : "bg-good"}` ``) |
| `hidden` | any | `false` | Hides the node and all in it (`Node.shown`). Any expression that is true or false |
| `id` | any | made from the tree | Names the node: the entity is `SCREEN-ID` (`menu-play`). Needed by `data-nav-*` |
| `key` | in a `.map` | none | Required in a list, as in Preact |
| `autoFocus` | a control | `false` | Takes the focus when the node is shown: when its screen starts, or the dialog or box it is in opens |
| `disabled` | `button` | `false` | The button cannot be used; it still takes the focus, so a list of disabled rows still scrolls (`Node.locked`) |
| `data-nav-up`, `data-nav-down`, `data-nav-left`, `data-nav-right` | a control | the rules decide | The `id` (as written, `"settings"`) the focus goes to that way. A string written in quotes, never an expression |
| `aria-modal` | `div` | `false` | `"true"`: while shown, only nodes in it can be used. A `dialog` always is |
| `onClick` | `button` | none | Runs when the button is used: accept, or a click |
| `onChange` | `input`, `select` | none | Runs when a person moves, switches or turns it |
| `onCancel` | `dialog` | none | Runs when back is pressed with the focus in it |
| `value`, `min`, `max`, `step` | `input type="range"` | `0`, `0`, `1`, `0.1` | As in HTML; numbers |
| `checked` | `input type="checkbox"` | `false` | As in HTML |
| `value` | `select`, `option` | first option | The chosen option's `value`: a string, a number or true or false, as the options are written (`value={2}`) |
| `value`, `max` | `progress` | `0`, `1` | As in HTML; numbers |
| `src` | `img` | required | The picture |

Any attribute may be an expression that changes: the node follows it each step.

In `onChange`, `e.currentTarget.value` is a number for a range input (in a browser it
would be a string) and the chosen option's `value`, of its own kind, for a `select`;
`e.currentTarget.checked` is true or false for a checkbox. `e.target` is the same. A
handler that does not read `e` leaves it out: `onChange={() => ...}`.

**With keys and a gamepad.** A button: accept uses it. A slider: left and right move it
by its `step`. A checkbox: accept switches it. A select: accept, left and right go to the
next or the one before, round its ends; no list opens. Up and down always move the
focus.

### Focus

- An element with `autoFocus` takes the focus when it is shown: when its screen starts,
  or when a `dialog` or a hidden box it is in opens. Give each screen, each dialog and
  each panel one.
- A dialog that closes gives the focus back to where it was when it opened.
- **Back.** The back action runs the `onCancel` of the innermost open `dialog` the focus
  is in, and goes no further out. For a screen's own Back, with no dialog, hear the
  action: `usePress("ui_back", () => ...)`.
- The focus is never on a hidden node. A disabled button takes it and refuses to be
  used. Arrows, the D-pad and the stick move it to the nearest control that way (see
  [What the game needs](#1-what-the-game-needs)); a scroll view moves to show the
  control it reaches. A view scrolls by the focus only: give a long list controls.
- Where the nearest is wrong, name the neighbour: `data-nav-down="settings"`.

## 4. Layout

Numbers in classes are design units (see [the frame in units](#1-what-the-game-needs)):
`--spacing` (default `1`) times the number, so `p-2` is 2 units. `[N]` is N units
exactly: `w-[110]`. There are no pixels: `w-[110px]` is refused, to say so.

What works as in a browser: `flex` rows and columns, `gap`, padding on every side,
`items-*` (default `stretch`, as in CSS), `justify-start`, `-center`, `-end`,
`-between` and `-evenly`, `flex-1`, sizes, `absolute` with insets, centring, scroll
views and stacking order (`z-*`). What today's layout cannot do, and refuses: margins
(`m-*`; use the parent's `gap` or padding), `flex-wrap`, `shrink`, `basis-*`,
`justify-around`, `max-w-*`/`max-h-*`, `relative`/`fixed`, and `absolute` children beside
children in the flow of one box. These wait for a flexbox of the engine's own.

- **A box with children in the flow** lays them out as a stack: `flex-col` (down) unless
  it says `flex`/`flex-row` (across) or `grid`. That is what a block does in a browser.
- **A hidden child takes no room**: the rest of its stack closes up.
- **A box whose children are all `absolute`** places each by its insets. To mix the two,
  wrap the flow in a `div` of its own.
- **Size.** A box with no `w-`/`h-` is as big as what it holds plus its padding. A text
  element is as big as its words unless it has a `w-` (then `truncate` and
  `text-left`/`text-right` work inside that width).
- **Stretching.** Children stretch across their stack (`items-stretch`, the default),
  unless they have their own `w-` in a column or `h-` in a row; a stack sized by its
  children is as wide as the widest. `w-full`/`h-full` stretch one child; `flex-1` shares
  out the room a sized stack has left. Children of a scroll view stretch across it the
  same way.

| Group | Classes | Becomes |
| --- | --- | --- |
| Flow | `flex`, `flex-row`, `flex-col`, `flex-row-reverse`, `flex-col-reverse` | `Stack` with `dir` right, right, down, left, up |
| Grid | `grid`, `grid-cols-N`, `auto-rows-[N]` | `Grid` with `columns` and `row` (the row height is required) |
| Gap | `gap-N` | `Stack.gap`, `Grid.gap` |
| Padding | `p-N`, `px-N`, `py-N`, `pt-N`, `pr-N`, `pb-N`, `pl-N` | the stack's or grid's padding on those sides |
| Alignment | `items-start`, `items-center`, `items-end`, `items-stretch` | across the stack: `Stack.align` 0, 0.5, 1, or stretched (the default) |
| Justify | `justify-start`, `justify-center`, `justify-end`, `justify-between`, `justify-evenly` | along a stack whose size is set: the room left goes before, around or between the children |
| Growing | `flex-1`, `grow` | stretched along its stack: shares the room the others leave |
| Size | `w-N`, `h-N`, `size-N`, `w-[N]`, `h-[N]`, `w-full`, `h-full`, `min-w-N`, `min-h-N` | `Node.w`, `h`, `min_w`, `min_h`; `full` stretches |
| Placement | `absolute` with `top-N`, `bottom-N`, `left-N`, `right-N`, `inset-0`, `inset-x-0`, `inset-y-0` | `Anchor` on that edge or corner, `dx`/`dy` the inset; `inset-*` stretches. Without insets: the top left |
| Centring | `left-1/2` with `-translate-x-1/2`, `top-1/2` with `-translate-y-1/2` | `Anchor` with `x` or `y` 0.5: one axis or both, beside an inset on the other (`left-1/2 -translate-x-1/2 top-2`) |
| Stacking | `z-0` to `z-50` | drawn over what has a lower `z`, with all it holds |
| Scrolling | `overflow-y-auto`, `overflow-x-auto`, `overflow-auto`, `overflow-hidden` (also `-scroll`) | `Scroll` with `axis` y, x, both, or a view that only clips. Needs a size |
| Colour | `bg-C`, `text-C`, `accent-C`, `bg-transparent`, `bg-C/N` | `Rect.color`, `Text.color`, the fill's or the mark's colour; `/N` (0 to 100) is how much it covers, on a box with no children in the flow |
| Dialog | `backdrop:bg-C/N` | a node over the whole frame behind the dialog, shown with it |
| Type | `font-S`, `text-base`, `text-lg`, `text-xl`, `text-2xl` | `Font.style` S from the theme; `Text.size` 1, 2, 3, 4 |
| Text | `text-left`, `text-center`, `text-right`, `truncate` | where the words sit in a text element's width (default centre); `truncate` cuts one line to the width with `...` |
| Opacity | `opacity-0` to `opacity-100` in Tailwind's steps | `Opacity.alpha`, of the node and all it holds |
| Moving | `translate-x-N`, `-translate-x-N`, `translate-y-N`, `-translate-y-N` | moves an `absolute` node by N units from where its insets put it (right and down for positive N, as in CSS) |
| Transitions | `transition`, `transition-opacity`, `transition-transform`, `duration-N` (milliseconds), `ease-linear`, `ease-in`, `ease-out`, `ease-in-out` | when a class that changes `opacity-*` or `translate-*` changes, the node goes there over the duration with a tween of the engine: the same frames on every replay. Default 150 ms, `ease-in-out` |
| Visibility | `hidden` | `Node.shown = false` |
| States | `focus:`, `focus-visible:`, `hover:`, `active:`, `disabled:` before `bg-C`, `text-C` or `ring-N` | the node's colour, or its ring, while focused, pressed or disabled |
| Look | `rounded-*` (and `rounded-tl-*` …), `border`, `border-N`, `border-C/N`, `shadow-sm` to `shadow-2xl`, `shadow-inner`, `shadow-C/N`, `ring-N`, `ring-C/N`, `bg-gradient-to-*` with `from-C/N`, `via-C`, `to-C/N` | `Corners`, `Border`, `Halo` and `Gradient` on the box's colour (it needs a `bg-C`): smooth at any size. Lengths are Tailwind's pixels as a quarter of a step of `--spacing` |
| Glass | `bg-C/N` on any box (the fill alone; what it holds, its border and its shadow are not faded), `backdrop-blur-sm`/`-md`/`-lg`/`-xl` (4, 12, 16, 24), `backdrop-saturate-N`, `bg-radial` and `bg-radial-[at_X%_Y%]` with `from-`/`via-`/`to-`, `border-t-white/N` (glass's thin highlight along the top) | `Rect.alpha`, `Backdrop`, `Gradient.radial`, `Border.light`. One blur strength a frame (the strongest wins); glass does not blur other glass; the blur exists only for glass the scene holds (a screen's nodes are, a box a script adds draws as its tinted fill); pale glass needs dark words or a darker tint (`bg-black/40` reads over any scene); a game's lowest tier should leave `backdrop-blur-*` out |

A slide-in is a class that changes with state: `` className={`absolute top-2 right-2 transition duration-300 ${shown ? "translate-x-0 opacity-100" : "translate-x-8 opacity-0"}`} ``.
Colours, sizes and layout do not transition yet.

`C` is a colour of the theme (`--color-C`), or `white` or `black`. `S` is a font of the
theme (`--font-S`).

**Text sizes.** The built-in font is 5 by 8 units a letter at `text-base`, 6 units from
one letter to the next and 10 from one line to the next; `text-lg` is twice that,
`text-xl` three times, `text-2xl` four times. At `fit = 180`, a `text-base` line is
180 / 10 = 18 lines to the frame's height, and `PLAY` is 23 units wide. A font of the
theme (`font-S`) has its own size, set by its style under `[fonts]`.

> **Note.** The pointer gives the focus to the node it moves onto, so `hover:` is
> `focus:` here, and so is `focus-visible:` (the gamepad's and keyboard's focus). Give
> one, or the same colour to each.

## 5. The theme

A theme is a CSS file with one `@theme` block of variables, imported by the screens
that use it (`import "./theme.css"`). Reskin the whole game by changing this one file.
Comments are allowed, and so is a first line `@import "tailwindcss";`, which does
nothing here.

```css
/* ui/theme.css */
@theme {
  --color-ink: #15171c;
  --color-panel: #1c1f27;
  --color-raised: #2c313c;
  --color-dim: #6b7180;
  --color-paper: #eceae6;
  --color-accent: #f2a53b;
  --color-good: #6fd16f;
  --color-bad: #d4402f;
  --font-sans: body;     /* every text's style unless it says another: a style under [fonts] */
  --font-title: title;   /* `font-title` */
  --spacing: 1;
}
```

```toml
# game.toml: the styles the theme names, and the file they are drawn from
[fonts]
body = { files = ["fonts/DejaVuSans.ttf"], size = 8, field = 4 }
title = { files = ["fonts/DejaVuSans.ttf"], size = 20, field = 8 }
```

`--font-sans` is Tailwind's default family: every text without a `font-*` class is
written in that style. `<h1 className="font-title text-accent">` is written in `title`.
A style's `size` is in design units, like everything else; `field` keeps it sharp at
any size.

| Variable | Default | Is |
| --- | --- | --- |
| `--color-NAME` | `white` and `black` only | A colour, `#rrggbb`, for `bg-NAME`, `text-NAME`, `accent-NAME` |
| `--font-NAME` | none: the built-in font | The name of a text style under `[fonts]` in `game.toml`, for `font-NAME`; `--font-sans` is every text's unless it says another. A theme names styles, never font files |
| `--spacing` | `1` | Design units per step of `p-`, `gap-`, `w-`, `h-`, the insets |

Anything else in the file is an error. Tailwind's own palette (`slate-800`) is not
built in: a game's colours suit its world, and its theme names them.

**What the look can be today.** Boxes with rounded corners, borders, soft shadows, rings
and linear gradients (the [interface](ui.md) page's "How a box looks"), colour with how
much it covers (`bg-black/50`, `opacity-*`), pictures (`img`), a dimmed frame behind a
dialog, and the text styles of `[fonts]`. Glass: a see-through box with children,
the scene blurred behind it, a round gradient (the table above).

## 6. Hooks and calls

From `preact/hooks`:

| Hook | Does here |
| --- | --- |
| `const [v, setV] = useState(initial)` | A value the component keeps, in the screens' script's `state`, so a snapshot and a replay keep it. `setV(x)` or `setV(old => ...)`. A number, string, boolean, or an array or object of those |
| `useEffect(() => { ...; return () => clearTimeout(id); }, [deps])` | Runs after the screen is drawn when a dependency changed, and once when the component mounts. Its cleanup runs before it runs again and when the component unmounts; a cleanup may only clear timeouts |
| `const v = useMemo(() => ..., [deps])` | Worked out again when a dependency changed |
| `const id = setTimeout(() => ..., ms)`, `clearTimeout(id)` | Runs the function after `ms` of the game's time, counted in steps (60 a second, so 2000 is 120 steps): the same on every replay, and kept in the world, so a snapshot keeps it. In an effect or a handler |

From `frost`, typed from the game itself, so a wrong name is a compile error. Import
what you use: `import { useField, useEvent, send, scene } from "frost"`.

| Hook or call | Does | Engine call |
| --- | --- | --- |
| `const [hp, setHp] = useField("hero", Health.value)` | A field of the named thing, read each step, and its setter, which writes it at once. `Health` is imported from `frost/components`; its fields have the game's types: a number, a string (`Quest.text`) or true or false | `get(find("hero"), "Health", "value")`, `set(...)` |
| `useEvent("coin", e => ...)` | Runs for each such event this step; `e.entity`, and `e.value` (a number; `useEvent<string>(...)` or `useEvent<boolean>(...)` for another kind) | `events("coin")` |
| `usePress("pause", () => ...)` | Runs in the step the action is pressed: the way to open and close a screen's parts from a key or a button | `input.just_pressed("pause")` |
| `useAction("move_x")` | The action's value this step, a number (-1 to 1 for a stick, 0 or 1 for a key) | `input.get("move_x")` |
| `useTuning("jump")` | A `[tuning]` value, a number | `tuning.jump` |
| `const keys = useKeys("start")` | The keys bound to the action on the device used last, as names (`["Enter"]`, or `["PadA"]` once a pad is used): for key caps that follow the player's hands | `input.keys("start")` |
| `const actions = useActions()` | Every input action of the game, each `{ action, keys }` as `useKeys` gives them: a controls screen read from the game | `input.keys` of each |
| `const id = useFocused()` | The `id` of the control with the focus, `""` when none: one `autoFocus` gave it, or a person moved it there. For a focus edge or a row that slides | the interface's `ui_moved` |
| `const frame = useFrame()` | `{ width, height }` of the frame in design units (the height is `[ui] fit`): one screen laid out for a wide frame, 4:3 and a phone held upright, by `?:` between class lists | `frame.size()` |
| `send("buy", value?)` | Sends an event the game's scripts read; `value` a number, a string or true or false | `send("buy", nil, value)` |
| `scene.load("level1.toml")` | Starts a scene once this step is over (`"level1"` finds `level1.toml` too) | `scene.load(...)` |

`frost/components` has every component the project declares under `[components]`.

> **Not yet.** The engine's own components (`Transform`, `Text`, `Node`) are not in
> `frost/components` in this version: bind a screen to the game's own components.

```tsx
import { useField } from "frost";
import { Health } from "frost/components";

const [hp] = useField("hero", Health.value);   // a number; leave the setter out to only read
const [hq] = useField("hero", Health.vlaue);   // error: Health has no field `vlaue`; did you mean `value`?
```

**Pausing.** A screen does not stop the game's clock: time is the game's. Pause by
data: a field the screen writes (`const [paused, setPaused] = useField("game", Game.paused)`)
that the game's scripts read, skipping their work and calling `physics.pause(true)`.

**When things happen.** Each step the screens' script runs after the game's scripts.
It hears every event of the step (the interface's, and what the game's scripts sent);
what a screen sends, and a field it writes, the game's scripts read in the next step.
A setter's write is the screens' own, in that step: blame names the screens' script and
the line under `// ui/menu.tsx:LINE`.

Hooks follow Preact's rules: called at the top of a component, never in a condition or
a loop. A component hidden by `{cond && <Part/>}` is unmounted: its state starts again
when it comes back, and its timeouts are cleared. One hidden by `hidden` keeps them.

## 7. The language

TypeScript, a subset, which the engine runs. What you can write:

| Kind | Taken | Notes |
| --- | --- | --- |
| Declarations | `const`, `let` (never reassigned), `function` components, arrow functions, `type` and `interface` (read and checked where they meet the hooks) | A value changes through a setter, never by `=` |
| Values | numbers, strings, `true`/`false`, template strings, arrays `[a, b]`, objects `{ a: 1 }`, spread `[...list, x]` and `{ ...item, count: 2 }` | No `null` or `undefined`: a value is always there; use `""`, `0`, `-1` or `false` |
| Operators | `+ - * / %`, `=== !== < > <= >=`, `&&`, `\|\|`, `!`, `?:` | A condition is true or false: `items.length > 0`, not `items.length`. `+` adds numbers or joins two strings; a string and a number join in a template string |
| Arrays | `a[i]`, `a.length`, `map`, `filter`, `reduce` (with a first value), `slice`, `concat`, `includes`, `indexOf`, `findIndex`, `some`, `every`, `join`, `[...a, x]` | Never changed in place: `push`, `pop`, `splice`, `sort` and `a[i] = x` are refused, each with the form that makes a new array (`[...a, x]`, `a.filter((_, j) => j !== i)`). `find` is refused, since it can give `undefined`: use `findIndex` and `a[i]`, or `filter` |
| Strings | `s.length`, `slice`, `includes`, `startsWith`, `endsWith`, `toUpperCase`, `toLowerCase`, `trim`, `String(n)` | `toUpperCase` and `toLowerCase` map every letter as TypeScript does, not ASCII alone: `"straße"` becomes `"STRASSE"`, and a final `Σ` becomes `ς` |
| Numbers | `Math.floor`, `round`, `ceil`, `min`, `max`, `abs`, `sqrt`, `Math.PI`, `Math.E`, `Infinity`, `n.toFixed(d)`, `Number(x)`, `parseFloat(s)`, `parseInt(s, radix?)`, `String(n)` | A 32-bit field writes 0.1 as `0.10000000149011612`: show it with `toFixed(1)` or `Math.round` |
| Statements | `if`/`else`, `return`, calls | No loops: make a list with `map`, choose with `filter` |
| Hooks | at a component's top, each on its own: `const keys = useKeys("start")` | Never inside a call or a condition (`cap(useKeys("start"))` is refused): a hook keeps its place among the component's hooks, step after step |
| Effects | set state inside `useEffect`; a cleanup on any branch, or none | A cleanup only clears timeouts |

- An empty array says its type: `useState<string[]>([])`.
- `{list.map(item => <Row key={item.id} ... />)}` renders an array of state, of a field or
  a `const`. Each row needs a `key`; a row's state follows its key, as in Preact. A list
  renders at most 32 rows: one that grows past that is an error at the step it does.
- `{text}` in an element writes a string, `{n}` a number, `{String(n)}` either.

### Numbers and text

Each conversion gives what TypeScript gives, on every machine, with one difference: no
screen ever makes `NaN` (a `NaN` in what the game keeps would never equal itself, and a
replay compares). Where TypeScript gives `NaN`, a screen gives `0`, and `Number("text")`
written there with text that is no number is refused when the screen compiles.

- `Number(x)`: a number as it is; `true` 1, `false` 0; text with its spaces (ASCII
  whitespace) trimmed: empty is 0, a decimal number (`-1.5`, `.5`, `1e3`) or `0x`, `0o`,
  `0b` followed by digits of that base and nothing else (`"0x 42"` is 0) is that number,
  past 2^53 the nearest double, `Infinity` with a sign is infinite; anything else 0.
- `parseFloat(s)`: the decimal number `s` starts with after its spaces, `Infinity` with a
  sign, else 0 (`"3.5kg"` is 3.5).
- `parseInt(s, radix?)`: the whole number `s` starts with after its spaces, with its sign,
  cut at the first character that is no digit of the radix (`"42.9"` is 42). The radix is a
  whole number from 2 to 36 written there; without one, 10, or 16 after `0x`. None: 0.
- `String(n)` and `${n}`: the shortest digits that read back as `n`, with no `.0`; `-0`
  is `0`; an exponent from `1e+21` up and below `1e-6` (`1e-7`), as JavaScript writes it.
- `n.toFixed(d)`: `d` places, the nearest, an exact half away from zero (`(2.5).toFixed(0)`
  is `3`, `(1.005).toFixed(2)` is `1.00` as its binary value says), `-0` as `0`.
- `Math.round(x)`: the nearest whole number, a half up (`-2.5` is `-2`).
- `a % b` takes the sign of `a` (`-7 % 3` is `-1`), as JavaScript; `/` never cuts to a
  whole number. A `% 0` or `0 / 0` is `NaN` in both: keep a divisor from 0.

## Examples

These screens are one game, compiled by the engine's tests as written here.

### A main menu with a settings dialog

```tsx
// ui/menu.tsx
import { useState } from "preact/hooks";
import { scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120] h-[18] rounded-md bg-raised text-paper focus:bg-accent focus:text-ink active:bg-paper";

export default function Menu() {
  const [settings, setSettings] = useState(false);
  const [music, setMusic] = useField("settings", Settings.music);
  const [shake, setShake] = useField("settings", Settings.shake);
  return (
    <div className="absolute inset-0 bg-panel">
      <div hidden={settings} className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2">
        <h1 className="font-title text-accent">Ice Run</h1>
        <button id="play" autoFocus className={BUTTON} onClick={() => scene.load("level1.toml")}>
          Play
        </button>
        <button id="settings" className={BUTTON} onClick={() => setSettings(true)}>
          Settings
        </button>
      </div>
      <dialog open={settings} onCancel={() => setSettings(false)}
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-ink rounded-lg border border-raised shadow-xl backdrop:bg-black/70">
        <h2 className="text-accent">Settings</h2>
        <label className="gap-2">
          <span className="w-[40] text-left text-paper">Music</span>
          <input type="range" autoFocus min={0} max={1} step={0.1} value={music}
                 className="w-[60] h-[8] bg-raised accent-accent focus:bg-paper"
                 onChange={e => setMusic(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className="w-[40] text-left text-paper">Shake</span>
          <input type="checkbox" checked={shake}
                 className="w-[8] h-[8] bg-raised accent-good focus:bg-paper"
                 onChange={e => setShake(e.currentTarget.checked)} />
        </label>
        <button className={BUTTON} onClick={() => setSettings(false)}>Back</button>
      </dialog>
    </div>
  );
}
```

### A HUD bound to game data, with a banner for two seconds

```tsx
// ui/hud.tsx
import { useEffect, useState } from "preact/hooks";
import { useEvent, useField } from "frost";
import { Health, Wallet } from "frost/components";
import "./theme.css";

export default function Hud() {
  const [hp] = useField("hero", Health.value);
  const [max] = useField("hero", Health.max);
  const [coins] = useField("hero", Wallet.coins);
  const [wave, setWave] = useState(0);
  const [shown, setShown] = useState(0);        // how many banners: each starts the timeout again
  const [banner, setBanner] = useState(false);
  useEvent("wave_started", e => { setWave(e.value); setBanner(true); setShown(n => n + 1); });
  useEffect(() => {
    const id = setTimeout(() => setBanner(false), 2000);
    return () => clearTimeout(id);
  }, [shown]);
  const low = hp < max / 4;
  return (
    <div className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-row gap-2">
        <progress value={hp} max={max}
                  className={`w-[80] h-[6] rounded-full bg-ink ${low ? "accent-bad" : "accent-good"}`} />
        <span className="text-paper">{`${Math.round(hp)} / ${Math.round(max)}`}</span>
      </div>
      <span className="absolute right-2 top-2 text-paper">{`Coins ${coins}`}</span>
      <span hidden={!banner}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-accent text-2xl">
        {`Wave ${wave}`}
      </span>
    </div>
  );
}
```

### A shop list with scroll

```tsx
// ui/shop.tsx
import { scene, send, useField } from "frost";
import { Wallet } from "frost/components";
import "./theme.css";

const ITEMS = [
  { name: "LAMP OIL", price: 5 }, { name: "ROPE", price: 12 }, { name: "BOOTS", price: 30 },
  { name: "BELL", price: 45 }, { name: "MAP", price: 60 }, { name: "CLOAK", price: 80 },
  { name: "KEY", price: 120 }, { name: "COMPASS", price: 150 },
];

function Row(props: { name: string; price: number; coins: number }) {
  return (
    <div className="w-full h-[14] flex flex-row gap-2 bg-ink rounded-sm">
      <span className="flex-1 text-left text-paper">{props.name}</span>
      <span className="text-accent">{props.price}</span>
      <button disabled={props.coins < props.price}
              className="w-[30] h-[12] rounded-sm bg-raised text-paper focus:bg-accent focus:text-ink disabled:bg-panel disabled:text-dim"
              onClick={() => send("buy", props.name)}>
        Buy
      </button>
    </div>
  );
}

export default function Shop() {
  const [coins] = useField("hero", Wallet.coins);
  return (
    <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-panel rounded-lg border border-raised shadow-xl">
      <h2 className="text-accent">{`Coins: ${coins}`}</h2>
      <div className="w-[150] h-[70] overflow-y-auto flex flex-col gap-1">
        {ITEMS.map(item => <Row key={item.name} name={item.name} price={item.price} coins={coins} />)}
      </div>
      <button autoFocus className="w-[120] h-[18] rounded-md bg-ink text-paper focus:bg-accent focus:text-ink"
              onClick={() => scene.load("level1.toml")}>
        Leave
      </button>
    </div>
  );
}
```

Moving down past the last row in sight scrolls the list by as little as shows the next.

### A pause menu with tabs, opened by an action

```tsx
// ui/pause.tsx: in level1.toml beside the HUD
import { useState } from "preact/hooks";
import { scene, usePress, useField } from "frost";
import { Game, Settings } from "frost/components";
import "./theme.css";

const TABS = ["Resume", "Sound", "Quit"];
const TAB = "w-[60] h-[14] text-paper";

export default function Pause() {
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState(0);
  const [, setPaused] = useField("game", Game.paused);
  const [music, setMusic] = useField("settings", Settings.music);
  const toggle = () => { setPaused(!open); setOpen(!open); };
  usePress("pause", toggle);
  usePress("ui_next", () => setTab(t => Math.min(t + 1, TABS.length - 1)));
  usePress("ui_prev", () => setTab(t => Math.max(t - 1, 0)));
  return (
    <dialog open={open} onCancel={toggle}
            className="absolute inset-x-0 top-1/2 -translate-y-1/2 flex flex-col items-center gap-3 p-4 bg-panel backdrop:bg-black/60">
      <div className="flex flex-row gap-1">
        {TABS.map((name, i) => (
          <button key={name} className={`${TAB} ${tab === i ? "bg-accent text-ink" : "bg-ink"} focus:bg-paper focus:text-ink`}
                  onClick={() => setTab(i)}>
            {name}
          </button>
        ))}
      </div>
      <div hidden={tab !== 0}>
        <button autoFocus className="w-[120] h-[18] bg-ink text-paper focus:bg-accent focus:text-ink" onClick={toggle}>
          Back to the road
        </button>
      </div>
      <label hidden={tab !== 1} className="gap-2">
        <span className="text-paper">Music</span>
        <input type="range" autoFocus min={0} max={1} step={0.1} value={music}
               className="w-[80] h-[8] bg-ink accent-accent focus:bg-paper"
               onChange={e => setMusic(e.currentTarget.value)} />
      </label>
      <div hidden={tab !== 2}>
        <button autoFocus className="w-[120] h-[18] bg-ink text-paper focus:bg-accent focus:text-ink"
                onClick={() => { setPaused(false); scene.load("title.toml"); }}>
          Quit to title
        </button>
      </div>
    </dialog>
  );
}
```

`Game = { paused = false }` is a component of the game, on a thing named `game`; the
game's script reads it each step and stops its work while it is true. Q and E, or L1 and
R1, change the tab; each tab's `autoFocus` takes the focus as it is shown.

### A bag: a grid, a detail panel and a list that grows

```tsx
// ui/bag.tsx
import { useState } from "preact/hooks";
import { send, useEvent, usePress } from "frost";
import "./theme.css";

type Item = { id: number; name: string };

export default function Bag() {
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<Item[]>([]);
  const [picked, setPicked] = useState(-1);
  const [made, setMade] = useState(0);
  usePress("bag", () => setOpen(o => !o));
  useEvent<string>("found", e => {
    setItems(list => [...list, { id: made, name: e.value }]);
    setMade(n => n + 1);
  });
  const at = items.findIndex(item => item.id === picked);
  const drop = () => {
    send("dropped", picked);
    setItems(list => list.filter(item => item.id !== picked));
    setPicked(-1);
  };
  return (
    <dialog open={open} onCancel={() => setOpen(false)}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-row gap-3 p-3 bg-panel">
      <div className="w-[130] grid grid-cols-4 auto-rows-[30] gap-1">
        {items.map(item => (
          <button key={item.id} className="w-[30] h-[30] truncate bg-ink text-paper focus:bg-accent focus:text-ink"
                  onClick={() => setPicked(item.id)}>
            {item.name}
          </button>
        ))}
      </div>
      <div className="w-[90] flex flex-col gap-2">
        <h2 className="text-accent">{items.length > 0 ? `${items.length} things` : "Empty"}</h2>
        <span hidden={at < 0} className="w-[90] truncate text-left text-paper">
          {at >= 0 ? `Picked: ${items[at].name}` : ""}
        </span>
        <button autoFocus disabled={at < 0} className="h-[16] bg-ink text-paper focus:bg-accent disabled:text-panel"
                onClick={drop}>
          Drop
        </button>
      </div>
    </dialog>
  );
}
```

Each button is its cell's size; `truncate` needs that width. The list starts empty and grows by one row for each
`found` event; Drop takes the picked row out by its `id`, and the rows after it move up,
each keeping its own state.

> **Not yet.** Importing a component or a `const` from another file under `ui/`
> (`import { Panel } from "./parts"`): this version refuses it; each screen file holds
> its own parts.

## What the compiler makes

For each game, `frost` writes under `.frost/ui/` beside the project file, which you
read and never edit (they are made again from the TSX):

- `NAME.toml` for each screen: its nodes, in the scene form the [interface](ui.md)
  page describes. A scene that includes `ui/NAME.tsx` includes these.
- `screens.form`: every screen's logic, which the engine runs after the game's scripts.
  It keeps each component's state in the world (`ui`, by the component's place in the
  tree, under the screens' name, `.frost/ui/screens.luau`, which `script.state` shows),
  writes the fields that changed, runs the handlers for the events its nodes send, and
  runs again only the components whose props, state or the fields they read changed.

`frost export` puts them in the exported game in place of the TSX. The player has no
compiler.

## What is refused

Each of these is an error with its code and a sentence. What still goes wrong without one
is listed after them.

- **Layout today's stacks cannot do**: margins (`m-*`: use the parent's `gap` or
  padding), `flex-wrap`, `shrink`, `basis-*`, `justify-around`, `max-w-*`, `relative`,
  `fixed`, and `absolute` children beside children in the flow. A flexbox of the
  engine's own comes next.
- **Breakpoints** (`sm:`, `md:`, `lg:`). A screen reads `useFrame()` and chooses its
  classes with `?:` (a `?:` may move a box to another side too).
- `ring-offset-*`, and a see-through box whose colour is a gradient with children in the
  flow (a gradient fades through a node of its own). A border, a ring or a shadow is drawn on a box's
  colour or picture: an edge alone is a box with `bg-black/0` (not yet: `border` with no
  colour).
- **A handler that is not written there**: `onClick={() => ...}` takes an arrow, or the
  name of a function of the file; a function passed in as a prop (`onClick={props.go}`) is
  not yet: pass what it does (an event's name, a tab's number) and call it there.
- **A class list made by a function** (`className={rowClass(lit)}`): a `const` string, a
  `?:` between strings or a template string of them is what is taken.
- **Animation** beyond opacity and moving (`animate-*`, a transition of colour or size).
- **Pixels**: `w-[110px]`; write `w-[110]`, design units.
- **Type** beyond the theme's styles: `font-bold` (unless the theme names a `bold`
  style), `leading-*`, `tracking-*`, `text-sm`, `text-xs`.
- **Elements**: anything not in the table above (`ul`, `li`, `a`, `form`, `textarea`,
  `input type="text"`, `svg`, `table`), and elements inside a text element or a button.
- **Changing an array in place** (`push`, `splice`, `a[i] = x`), and a list of more than
  32 rows.
- **Imports** other than `preact`, `preact/hooks`, `frost`, `frost/components` and the
  theme; components shared between files come next.
- **Pausing the game's clock** from a screen: pause by a field the game reads.
- **Browser code**: `document`, `window`, `fetch`, `setInterval`, `class` components,
  `useRef`, `useContext`, `useReducer`, `useLayoutEffect`, and a cleanup that does more
  than clear timeouts.
- **Text entry** (`input type="text"`), Tab between controls, a view scrolled by the
  stick or the wheel with nothing to focus, and right-to-left text.
- **Long lists.** A list renders at most 32 rows; thousands of rows of any height need a
  scroll view that makes only the rows in sight, which is not in this version.

## What goes wrong without a word

Known, and not mended yet. Look at the picture when you use one of these:

- `justify-end` with a `gap`: the gap also stands beside the free room, so children that
  fill the row lie one gap too far. Put an empty box of the width you want before them.
- `transition-all` or a `transition` on a width: it jumps. Opacity and `translate-*` move.
- A gradient that starts see-through (`from-black/0`) draws nothing. Turn it round, so the
  see-through colour is the last.
- A `progress` with `rounded-*`: the track is rounded and the fill is not, and what is
  written after it is drawn under the fill. Put what lies over it in a box one deeper.
- A button stays lit by `hover:` after the pointer has left it, because the pointer moves
  the focus.

## What this version has

| Part of this page | Built | Held by |
| --- | --- | --- |
| Screens per scene, `include = ["ui/NAME.tsx"]`, mount and unmount with the scene | Yes | `fixtures/ui2` and its recorded run |
| Elements, attributes, classes, the theme, `--font-*` | Yes | `fixtures/ui2`; every code block of this page compiles (a test) |
| Focus: `autoFocus`, dialogs give it back, disabled rows focusable, default `ui_*` actions | Yes | `fixtures/ui2`'s run (keyboard and pad actions) |
| `useState`, `useEffect` with a timeout cleanup, `useField` and its setter, `useEvent` | Yes | `fixtures/ui2`'s run (the banner clears at 120 steps) |
| `useMemo`, `usePress`, `useAction`, `useTuning`, lists of state with keys, transitions | Compiled | this page's pause and bag examples compile; no recorded run plays them yet |
| Save a `.tsx` under `frost dev`: the nodes that changed made again, state kept | Yes | measured from the save to the step, on an M4 Max: 7.5 ms in the smallest project; in a real game, on a busy machine, 45 ms by the median with its two screens alone and 158 ms with its whole 3D world |
| `frost export`: the compiled screens, never the TSX | Yes | the desktop player replays `fixtures/ui2` to the same world |
| Engine components in `frost/components`, imports between `ui/` files, Tab | Not yet | |

## How you know it worked

```sh
frost check game.toml       # every error: file, line, column, code, "did you mean"
frost dev game.toml         # play; save a .tsx and it changes in place
frost test game.toml        # the recorded run replays the menu to the same checksum
```

Over the protocol, `ui.tree` reads the laid-out nodes the screens became.

## Where next

- [Interface](ui.md): the nodes, focus rules and actions underneath.
- [Interface reference](../../reference/ui.md): every field a class becomes.
