# Coming from Unity

You can keep writing C#, with `frost install csharp` and the .NET SDK 10. What changes: the
game runs at a fixed step, so every run replays exactly. `frost skills --port`, run in your
Unity project, gives your AI agent the skills that port it: scenes, prefabs, input and
physics are converted from their text files, and the agent ports your scripts one at a time,
proving each with a recorded run. Scrap Riot, a game first made in Unity, was ported to
Coldwave with its scripts rewritten in Luau, and its recorded play-throughs replay exactly.

## What maps to what

| Unity | Coldwave |
| --- | --- |
| GameObject | A thing: a number with an optional name, made of components ([things](../concepts/things.md)) |
| `Transform`, `SpriteRenderer`, `Rigidbody2D` | Components: `Transform`, `Sprite`, `Body`, `Collider` |
| Your MonoBehaviour's fields | Your own component, declared under `[components]` in `game.toml` |
| `Update` and `FixedUpdate` | One `Step(dt)`, called 60 times a second at a fixed step |
| `Start` and `Awake` | `OnScene`, called when a scene has started |
| Scene (`.unity`) | A scene: a TOML file of named things and their components ([scenes](../concepts/things.md#the-games-scenes)) |
| Sorting layer and order in layer | `layer` on `Sprite`, `Rect` and the like; a `SortingGroup` is `Order = { group = true }`, its renderers' order their `Order.at` within it |
| `SpriteMask` | `Mask = {}` on a thing with the mask's sprite: what is under it (`Parent`) is shown where the picture's alpha is half or more; nothing outside a mask, and no sorting range |
| Prefab | No prefab asset yet. Spawn the thing from a script, or keep the group in a scene |
| ScriptableObject | A data file a script reads (`data("levels/one.toml")`), or `[tuning]` numbers |
| Inspector values in Play mode | `[tuning]` numbers, changed while the game runs |
| Input System actions | `[input] actions` and `[input.keys]` in `game.toml`, read with `Input.Get` |
| Play mode tests | A recorded run that `frost test` replays to a checksum ([recorded runs](../concepts/runs.md)) |

## Movement

A hero that walks left and right. In Unity, with its older Input Manager:

```csharp
public class Hero : MonoBehaviour
{
    public float speed = 90f;

    void Update()
    {
        transform.position += Vector3.right * Input.GetAxis("Horizontal") * speed * Time.deltaTime;
    }
}
```

In Coldwave, with a `move_x` action in `game.toml` and a thing named `hero` in the scene:

```csharp
using Coldwave;

[State]
public struct Game
{
    public Thing Hero;
}

public static class Main
{
    public static void OnScene(string scene, ref Game game)
    {
        game.Hero = World.Find("hero");
    }

    public static void Step(float dt, TransformColumns transform, ref Game game)
    {
        int row = transform.Row(game.Hero);
        if (row >= 0) transform.X[row] += Input.Get("move_x") * 90 * dt;
    }
}
```

The `[State]` struct is what the script remembers between steps. It is saved with the game
and restored when a run replays, so the hero is found once in `OnScene` and kept.

## Instantiate becomes spawn

In Unity:

```csharp
Instantiate(coinPrefab, new Vector3(40, 90, 0), Quaternion.identity);
```

In Coldwave, the components are named and their fields set:

```csharp
Thing coin = World.Spawn("Transform", "Sprite", "Coin");
World.Set(coin, "Transform", "x", 40);
World.Set(coin, "Transform", "y", 90);
World.Set(coin, "Sprite", "image", "art/coin.png");
```

## An agent ports it and proves each piece

`frost skills --port`, run in your Unity project, installs the port skills for Claude
Code (for Codex, add `--out .agents/skills`). The agent lists every scene, prefab, script, input
action, sound, interface screen and behaviour of your game as a row of a status file,
converts scenes, input and physics settings, rewrites the scripts in C#, and works
through the rows until each one is verified by a named check. It does not call a port
complete before that. Small Godot and Defold sample projects already port end to end,
with their behaviour tests passing (`fixtures/port` in the engine's source). No Unity project has
been ported end to end with such tests yet.

What it does not convert: scripts, interface, animation, particles and shaders are
rewritten, not converted. A game that builds its world in code converts almost nothing automatically.

## What carries over

- **C#.** Scripts ending in `.cs` get the same engine calls as Luau and reload while the
  game runs ([gameplay in C#](../guides/csharp.md)).
- **Your art.** PNG and JPEG pictures, glTF models with their clips, WAV sounds and OGG music.
  FBX is not read: export glTF, or the port skill converts it where Blender is installed.
- **Thinking in components.** A thing is what its components make it.

## What changes

- **Unity's API.** `MonoBehaviour`, `transform.position` and `Time.deltaTime` do not exist.
  Components reach `Step` as columns; the rest are calls such as `World.Find` and
  `Input.Get`.
- **The frame rate does not change the game.** Every step is 1/60 s of game time. Do not
  read the clock to decide anything.
- **C# runs on the desktop, on phones and on the web**: compiled ahead of time on a desktop
  and a phone; on the web with .NET's runtime, or with no .NET when every script is marked
  for [Fusion](../guides/fusion.md). A multiplayer
  game must be written in Luau
  ([what works today](../status.md)).

## Next

[Your first game](../../first-game.md) takes about ten minutes.
[A first-person game, from its template](../walk/first-person.md) starts from Flint, a
first-person starter with mouse look, a pistol and waves of targets.
[C# or Luau](../../agents/recipes/csharp-or-luau.md) helps you choose.
