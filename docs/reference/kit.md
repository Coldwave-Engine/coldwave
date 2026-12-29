# kit

Use when porting C# from another engine.

# The kit: C# brought from another engine

A library of C# a game opts into, for code written against another engine's
`Vector3`, `Mathf`, `Quaternion`, `Color`, `Time`, `Random`, `transform` and coroutines.
It is not part of the engine's API: a game that does not ask for it has none of it.

```sh
frost add kit            # in the game's folder; or: frost add kit GAME.toml
```

writes six files into `kit/` beside the project file and names them under `libraries`
(`kit/View3D.cs` for `space = "3d"`, `kit/View2D.cs` otherwise). From then on they are
the game's own: read them, add to them, and a later `frost` leaves them as they are, so
a shipped game's numbers do not move under it. A script takes them in with

```csharp
using Coldwave;
using Coldwave.Kit;
```

In place of `using UnityEngine;`. With `using System;` too, `Random` is two types: write
`using Random = Coldwave.Kit.Random;`.

## What is the same, and what is not

Names, members, operators and conventions are the ones that code already uses:
`Vector3.up`, `v.normalized`, `a + b * 2f`, `Quaternion.Euler(x, y, z)` in degrees (z,
then x, then y), `q * v`, `Mathf.Lerp` held from 0 to 1 and `LerpUnclamped` not,
`Mathf.Round` to the even, `Mathf.Sign(0) == 1`, `==` on a vector "as good as equal".

What differs, each because a game here is the same on every machine and every replay:

- **Numbers are this engine's, not another's.** Every result is the same bits on every
  target. `+ - * /` and `Sqrt` are every chip's; sine, power and their kin are the
  engine's own (`Maths`), rounded to `float`. Another engine's last digit is not
  promised: `Mathf.Pow(2f, 0.5f)` there is whatever that machine's library gives.
  `Quaternion.Euler` and `Slerp` are `Quat.Turn` and `Quat.Slerp` rounded to `float`,
  to the bit: a scene's `turn` and a Luau script's `quat`.
- **Axes are right-handed, y up.** The sums are the same (`Euler(0, 90, 0) * forward` is
  `right`, `Cross(right, up)` is `forward`), and `forward` (+z) is a model's front. What
  mirrors is the picture: +x is to the left of a model facing +z, and a camera looks
  along its own -z (`Quaternion.LookRotation(-direction)` for a camera).
- **`float` here, `double` in the engine.** A vector or a turn becomes the engine's tuple
  without a word (`Quat.Slerp(a, b, t)`, `World.Place`); a tuple becomes one by a cast,
  `(Quaternion)Quat.Look(x, y, z)`, since a `double` is rounded.
- **Time is a clock the game keeps.** There is no static `Time`: a static is not put
  back with the game. `Clock` goes in the `[State]` struct, and one line at the top of
  `Step` gives the familiar name:

  ```csharp
  Clock Time = game.Clock.Tick(dt);     // then Time.deltaTime, Time.time, Time.frameCount
  ```

  `time` is steps times the step. `unscaledTime` and `unscaledDeltaTime` are the same
  numbers; there is no `timeScale` and no `realtimeSinceStartup` (a replay has no clock).
- **`Random` is the game's seeded source** (`World.Random`): other numbers than another
  generator's, the same on every run. `Range(int, int)` leaves out its upper end, as
  there. The seed is the project file's `seed`; there is no `InitState`.
- **Writes land when the step returns.** After `transform.localPosition = p;` the same
  step still reads the old `localPosition` (`World.Get`): keep `p` in a local.
  `position` and `rotation` (`World.Placed`) do answer with what the step wrote so far.

## Kept with the game

A struct whose every field is a public `bool`, `int`, `uint`, `float` or `double` can
be a field of the `[State]` struct, in any game, kit or not. The world keeps it as a
table under the field's name, as a Luau script's `state.target = { x, y, z }`. So a `Vector3`, a `Color`, a
`Quaternion`, a `Clock` and a `Sequence` are kept, checksummed, snapshotted and put back:

```csharp
[State]
public struct Game
{
    public Clock Clock;
    public Sequence Launch;
    public Vector3 Target, Velocity;
}
```

A `List<Vector3>` is not kept: keep three `List<float>`, or a component's columns.

## Sequences beside coroutines

A coroutine is the engine's own (`Coroutine.Start(Open(door))`, `yield return
Wait.Seconds(0.5f)`; `frost reference csharp-flow`), kept in the world where it stopped. A
`Sequence` is the other way: three whole numbers in `[State]`, for a sequence a step
writes out each time. Each step, between `Begin()` and `End()`, write the stages in order:

```csharp
ref Sequence s = ref game.Launch;         // s.Start() where StartCoroutine was
s.Begin();
if (s.Do()) Open();                       // once
s.Wait(30);                               // yield return null, 30 times
s.WaitSeconds(0.5f, dt);                  // yield return new WaitForSeconds(0.5f)
if (s.During(60)) Fade(s.T(60));          // a loop of 60 steps; T goes up to 1
s.WaitUntil(game.Score > 3);              // yield return new WaitUntil(...)
if (s.Do()) Close();
if (s.End()) { }                          // true in the step it ends
```

A stage runs when the sequence gets to it, and the next one in the same step, until one
waits. Stages are counted by the order they are called in: call the same ones every
step, never one inside an `if` that changes. Seconds become steps once, by
`Clock.Steps(seconds, dt)`: the next whole number at or above. `Running`, `Stop()`,
`WaitWhile`. For one sequence a thing, keep `Stage` and `Waited` as fields of a component.

## A thing as an object

```csharp
ThingView transform = World.Find("ship");
transform.position += transform.forward * speed * Time.deltaTime;
transform.rotation = Quaternion.Slerp(transform.rotation, facing, 6f * Time.deltaTime);
```

`ThingView` is a `Thing` with members; each is the engine's own call when it is used
(`World.Get`, `World.Set`, `World.Place`, `World.Placed`), nothing cached, nothing done
each step. `localPosition`, `localRotation`, `localScale`, `localEulerAngles` are the
`Transform`, local to `Parent`; `position`, `rotation`, `eulerAngles`, `forward`, `up`,
`right` are in the world. Also `SetPositionAndRotation`, `SetLocalPositionAndRotation`
(one write), `Translate`, `Rotate`, `LookAt`, `TransformPoint`, `InverseTransformPoint`,
`TransformDirection`, `InverseTransformDirection`, `parent`, `exists`, and `thing` for
the engine's calls. In 2D the turn is about z (`localAngle`, `Rotation`), z reads 0.

What it does not do, and what to write:

| Elsewhere | Here |
| --- | --- |
| `GetComponent<Health>().left` | `World.Get(view.thing, "Health", "left")`, or `HealthColumns` in `Step` |
| `SetActive(false)` | the same call hides what is drawn (`Opacity.alpha`; give the thing `Opacity = {}`); it still moves, collides and is found. To stop it, keep a flag or despawn it |
| `SetParent(other)` | `SetParent("name")`, by the parent's name (`Parent.of`; give the thing `Parent = {}`); it keeps its local numbers, as `SetParent(other, false)` |
| `position =` under a scaled parent | refused in a sentence: write `localPosition` |
| `transform.Find("child")`, `GetChild` | `World.Find("name")`, `World.Tagged("tag")` |
| `Instantiate(prefab)`, `Destroy` | `World.Spawn("Transform", "Mesh", name: "x")`, `World.Despawn` |
| `Debug.Log`, `Input.GetKey` | `World.Print`, `Input.Held("action")` |

## What is in it

- **`Mathf`**: `PI`, `Deg2Rad`, `Rad2Deg`, `Epsilon`, `Infinity`, `NegativeInfinity`;
  `Sin` `Cos` `Tan` `Asin` `Acos` `Atan` `Atan2` `Sqrt` `Pow` `Exp` `Log` `Log10`; `Abs`
  `Sign` `Min` `Max` `Clamp` `Clamp01` `Floor` `Ceil` `Round` `FloorToInt` `CeilToInt`
  `RoundToInt`; `Lerp` `LerpUnclamped` `InverseLerp` `MoveTowards` `SmoothStep` `Repeat`
  `PingPong` `DeltaAngle` `LerpAngle` `MoveTowardsAngle` `Approximately`;
  `SmoothDamp(current, target, ref velocity, smoothTime, maxSpeed, deltaTime)` with the
  step's `dt` given; `GammaToLinearSpace` `LinearToGammaSpace` `IsPowerOfTwo`
  `NextPowerOfTwo`. Not `PerlinNoise`.
- **`Vector3`** (`Vector2` and `Vector4` alike, less what needs three): `x y z`, `zero`
  `one` `up` `down` `left` `right` `forward` `back`, `magnitude` `sqrMagnitude`
  `normalized` `Normalize` `Set`; `Dot` `Cross` `Distance` `Angle` `SignedAngle` `Lerp`
  `LerpUnclamped` `MoveTowards` `ClampMagnitude` `Project` `ProjectOnPlane` `Reflect`
  `Scale` `Min` `Max`; `+ - * / == !=`. Not `Slerp`, `RotateTowards`, `SmoothDamp`,
  nor `Vector2Int` and `Vector3Int`.
- **`Quaternion`**: `identity`, `Euler`, `AngleAxis`, `LookRotation`, `FromToRotation`,
  `Inverse`, `Slerp`, `SlerpUnclamped`, `Lerp`, `LerpUnclamped`, `Angle`, `RotateTowards`,
  `Dot`, `Normalize`, `normalized`, `eulerAngles`, `ToAngleAxis`, `q * q`, `q * v`.
- **`Color`**, `Color32`: `r g b a`, the named colours, `Lerp`, `LerpUnclamped`,
  `HSVToRGB`, `RGBToHSV`, `grayscale`, `maxColorComponent`, `linear`, `gamma`, operators.
  The engine's colour is a number: `World.Set(e, "Rect", "color", c.ToRgb())`,
  `Color.FromRgb(0x336699)`; alpha is `Opacity.alpha`.
- **`Random`**: `value`, `Range`, `insideUnitCircle`, `insideUnitSphere`, `onUnitSphere`,
  `rotation`. **`Clock`**, **`Sequence`**, **`ThingView`**: above.

## Fusion

A game on the kit, its values and its `ThingView` with it, is one Fusion compiles whole when
the rest of its C# is, and ships as machine code for the desktop when it asks
(`[csharp] fusion = "native"`). `Mathf`, `Clock` and `Sequence` are marked `[FusionCompile]` and
are called from a marked class; the values are not, so a class marked for the web that names a
`Vector3` is `CW100` at its line.
