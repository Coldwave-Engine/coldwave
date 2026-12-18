# How a game is made

Every Coldwave game is built from the same few pieces: things, the components that say
what each thing is, scenes that hold them, and scripts that move them. Read this page
once and the rest of the docs will fit together.

::: assumes
You have played a template with `frost dev` ([Your first game](../start/first-game.md)).
:::

Four words this page uses. A **thing** is anything in your game: the hero, a coin, the
camera. A **component** is a small record of named values on a thing, such as where it is
or its colour. A **scene** is a file of things: one level, menu or room. A **script** is
code the engine runs every **step**, one sixtieth of a second of game time.

![The hero's parts in the editor's Inspector: Transform, Sprite, Body, Script and Tags](../../media/editor.png)

::: ways
::: way Ask your agent
> Give the coin a value, and add it to the score when the hero touches it.

The agent declares a `Coin` component with a `value` field in the project file, gives
the coin that component in the scene, adds the few script lines that read it, and runs
`frost check` and `frost test` before showing you the result.
:::
::: way In the editor
::: snippet editor/snippets/things.md
:::
::: way By hand
```toml
[coin]
Transform = { x = 200, y = 90 }
Rect = { w = 8, h = 8, color = 0xf5c542 }
Coin = { value = 5 }
```
:::
:::

## Things and components

Everything in your game is a thing. A thing (the engine's code calls it an entity) is a
number and, if you give it one, a name. On its own it does nothing.

What a thing is comes from its components. A component is a small record of named
fields. `Transform = { x = 40, y = 90 }` says where a thing is.
`Rect = { w = 12, h = 12, color = 0xf2364b }` says it is drawn as a red square.

There are no classes and no inheritance. A thing that should fall gets a `Body`. A thing
that glows gets an `Emission`. A script finds things by what they have.

## The engine's components and your own

The engine declares the components its own systems read. Some draw (`Transform`, `Rect`,
`Sprite`, `Text`, `Camera`, `Mesh`, `Light`), some move things in physics (`Body`,
`Collider`, `Mover`, `Joint`), some build the interface (`Node`, `Button`, `Bar`) and
some animate (`Clip`, `Tween`). Each one's fields and defaults are in the
[reference](../../reference/index.md).

Some things need no script at all. `Spin = { rate = 90 }` turns a thing 90 degrees a
second, with nothing else written ([reference](../../reference/animation.md)).

When the engine has nothing for what you want, you declare a component of your own, in the
project file under `[components]`: a name, and its fields with their defaults. The default also sets the field's type: `0.0` is a number,
`0` a whole number, `""` text, and `false` true or false.

```toml
[components]
Spinner = { speed = 90.0 }
Coin = { value = 1 }
```

`Spinner` is the engine's `Spin` written by hand: the sample below turns every `Spinner`
in its script. That is how you make a behaviour the engine does not have.

Give each kind of thing a component of its own, even an empty one (`Coin = {}`). Then
`each("Coin")` finds every coin, and the editor groups them. A name the engine already
uses cannot be one of yours: the engine names the clash (`E0528`), and you rename yours.

## A scene

A scene is one level, menu or room of your game. It is a TOML file of things: each table
is one thing, its key is the thing's name, and its entries are its components. This is
the small game the learning pages share:

::: include examples/basics/scene.toml

## A script

A script reads and writes fields by name, finds things by name or by their components,
makes and removes things, and sends events. The engine runs each script's `step(dt)`
sixty times a second.

::: include examples/basics/main.luau
::: include examples/basics-cs/main.cs
::: include examples/basics-cs/score.cs

These calls are most of what a script does:

| Call | Does |
| --- | --- |
| `find("hero")` | The named thing, or nil |
| `each("Spinner", "Rotation")` | Every thing with both components |
| `get(e, "Transform", "x")`, `set(e, "Transform", "x", 40)` | Read or write one field |
| `has(e, "Coin")` | Whether it has the component |
| `spawn({ name = "spark", Transform = { x = 1, y = 2 } })`, `despawn(e)` | Make or remove a thing, and what is under it |
| `send("picked", e, 5)`, `events("picked")` | Send an event, or read this step's events of that name |

## Names and parents

A name belongs to one living thing at a time. The scene's keys give names, and so does
`spawn({ name = ... })`.

A thing can sit under another with `Parent = { of = "name" }`. Under a thing with a
`Transform`, its own `Transform` is measured from its parent, so it moves with it. Under a
group (a named thing with no `Transform`) nothing moves; the thing is only filed there.
Removing a thing removes what is under it. The
[third-person sample](../../examples/third-person/yard.toml) puts the hero's drawn capsule
under the capsule that physics walks.

## The game's scenes

The project file says which scene the game starts in (`scene`), which other scenes
scripts may switch to (`scenes`), and which scripts run (`scripts`). This sample starts in
one level and has a second to switch to:

::: include examples/two-scenes/game.toml

::: details In the editor
::: snippet editor/snippets/scenes.md
:::

## Switching scenes

`scene.load("level2.toml")` changes the scene at the end of the step. Every thing of the
old scene goes, so every thing a script kept is gone too. Once the new things are in
place, and before anything is drawn, the engine calls the script's `on_scene(name)`. It
does so for the first scene as well. Set each scene up there, and find its things again
with `find`.

::: include examples/two-scenes/main.luau
::: include examples/two-scenes-cs/main.cs

`state` outlives the switch; things do not.

## Sharing what several scenes have

What several scenes share, such as the camera, the interface and the lights, goes in one
file that the others include. Never copy it into each level.

::: include examples/two-scenes/common.toml

::: include examples/two-scenes/level2.toml

A name written in two of the files is an error (`E0106`), and an included file includes
nothing itself. The whole project file is in the [project reference](../../reference/project.md).

A world too big to keep loaded at once is cut into scenes on a grid that stream in and
out; see [Streaming worlds](../guides/streaming.md). A scene is plain text, so a program
can write one too, or change the running game over the [protocol](protocol.md).

## What is not a component

What a script keeps in `state` is game state too: numbers, text, true or false, and
tables of those. A script's own `local` outside its functions is not. It is a cache, and
a reload, a rewind or a test does not bring it back.
[What to keep where](runs.md#what-to-keep-where) says why that matters.

## How you know it worked

`frost check` loads every file, including each scene a script may switch to. It names any
component nobody declared and any scene missing from `scenes`, with its file and line. On
the basics game it says:

```text
checked 3 files: no problems (it loads and plays its first second; `frost test` plays the whole recording)
```

## Where next

- [Steps and recorded runs](runs.md): why every run plays the same, and how a recorded
  play becomes a test.
- [A 2D game, from blank to a web page](../walk/2d.md): build a whole game with these pieces.
- [Gameplay in Luau](../guides/luau.md): the scripting language, call by call.
- [Scene editing](../../editor/scene.md): pick, change and add things in the editor.
- [Reference](../../reference/index.md): every component, its fields and defaults.
