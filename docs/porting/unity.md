# Porting a Unity game to Coldwave

An agent skill does the port with you, in Claude Code or Codex, inside your Unity
project. It aims at a whole, verified port and tells you plainly how far it got. Expect
the mechanical part (scenes, art, input, physics setup) to take minutes; the scripts
take as long as rewriting them takes, which the skill does one at a time and proves
as it goes.

## Start

Install `frost` ([Install](https://coldwave.sh/start/install)), then in your Unity project:

```sh
frost skills --port                     # Claude Code: .claude/skills/port-from-*
frost skills --port --out .agents/skills  # Codex
```

Ask: "port this game to Coldwave". The skill works in a new folder beside your project
and never writes inside it, never builds or runs your Unity project unless you ask,
and never opens files that hold keys or credentials.

## What happens

1. **Inventory.** Every scene, prefab, script, input action, physics setup, sound, UI
   screen and behaviour of your game becomes a row of `PORT-STATUS.md`, with how it will
   be proven. The plan goes in `PORT-PLAN.md`.
2. **Mechanical conversion.** `unity_scene.py` reads your scenes and prefabs as text (Asset Serialization must be Force Text) and resolves every reference through the `.meta` files: GameObjects, transforms, sprites (sheet frames, pivots, 9-slice), 2D and 3D colliders and rigidbodies, cameras, lights, meshes, TextMeshPro text, prefab instances with their overrides, each MonoBehaviour's serialized values, the Input System actions or the old Input Manager, gravity and the layer collision matrix. FBX models go through Blender with no window if you have it installed; otherwise the skill asks you to export glTF.
3. **Scripts.** C# stays C#: each MonoBehaviour is rewritten for Coldwave's fixed step, with a mapping of Unity calls to Coldwave's (`Update` to `Step`, `OnTriggerEnter2D` to sensor events, `Instantiate` to `World.Spawn`, `PlayerPrefs` to `Save`). Code that does not touch UnityEngine ports almost line for line, and your EditMode tests become behaviour rows.
   `frost add kit` takes the largest rewrite away: `Vector3`, `Quaternion`, `Color`,
   `Mathf` and `Random` compile as written (call sites below; `frost reference kit`).
4. **The loop.** For each row: convert or port it, `frost check` until clean, then prove it:
   a recorded run with golden shots (`frost test`), or a behaviour test written from your
   original code that plays a recording and checks what the script keeps. A row is
   verified only with the check that proves it, named in the table. Failures go back
   into the loop with the exact error.
5. **The report.** `PORT-REPORT.md`: what converted automatically, what was ported by
   hand, what is missing, and the next step for each remaining row.

`PORT-STATUS.md` is the skill's memory: stop at any time, and a new session resumes
at the next row.

## What "done" means

The skill says the port is complete only when every row is verified (or skipped for a
stated reason, such as an editor-only tool) and a final pass is clean: `frost check`,
every recording under `frost test`, every behaviour test, and a long headless play. Until
then it says "NOT COMPLETE: N of M rows verified" and lists what is left. Something
Coldwave cannot do yet stays in the table as `blocked:` with the missing engine feature
named, and the port is not called complete.

## What to expect from Unity

A game laid out in scenes and prefabs comes across largely by conversion. A game that builds its world in code (common in Unity) converts little mechanically: the inventory says so, and the work is porting that code. Our test case, a 2D game first made in Unity, is such a game: its one scene holds a camera and a driver, and the converter brought across 2 of floor 1's 1,197 things; the finished hand port is the size of work the loop measures. Things with no Coldwave counterpart yet are listed in the skill (in-app purchases, haptics, sounds you can stop, custom shaders, a sprite shown outside a mask, 2D lights).

## Call sites, with the kit

In the port's folder: `frost add kit`, then `using Coldwave.Kit;` where `using UnityEngine;`
was. The left column then compiles as written or becomes the right one; every result is
the same on every machine, and none is promised to be Unity's last digit.

| Unity | Coldwave with the kit |
| --- | --- |
| `new Vector3(x, y, z)`, `Vector3.up`, `a + b * t`, `v.normalized`, `v.magnitude` | as written |
| `Vector3.Dot`, `Cross`, `Lerp`, `Distance`, `Angle`, `MoveTowards`, `ProjectOnPlane`, `ClampMagnitude` | as written |
| `Vector2`, `Vector4`, `Color`, `Color32`, `Color.Lerp`, `Color.HSVToRGB` | as written |
| `renderer.material.color = c` | `World.Set(e, "Rect", "color", c.ToRgb())` (`Tint` on a mesh); alpha is `Opacity.alpha` |
| `Quaternion.Euler`, `identity`, `LookRotation`, `AngleAxis`, `Slerp`, `Inverse`, `FromToRotation`, `q * v` | as written; axes are right-handed, so +x is a model's left, and a camera looks along -z |
| `Mathf.Max`, `Sin`, `Clamp01`, `Lerp`, `RoundToInt`, `MoveTowards`, `SmoothStep`, `Repeat`, `DeltaAngle`, `PI`, `Rad2Deg` | as written |
| `Mathf.SmoothDamp(a, b, ref v, t)` | `Mathf.SmoothDamp(a, b, ref v, t, Mathf.Infinity, dt)` |
| `Mathf.PerlinNoise` | not in the kit: `Hash.Unit(x, y)` is a hash, not smooth |
| `Time.deltaTime`, `Time.time`, `Time.frameCount`, `Time.unscaledTime` | as written, after `Clock Time = game.Clock.Tick(dt);` at the top of `Step`, with `public Clock Clock;` in `[State]` |
| `Time.timeScale`, `Time.realtimeSinceStartup` | a number the game keeps; `Time.time` |
| `Random.Range`, `Random.value`, `Random.insideUnitSphere`, `Random.onUnitSphere`, `Random.rotation` | as written (other numbers than Unity's, the same every run) |
| `Random.InitState(n)` | `seed = n` in the project file |
| `transform.position`, `.rotation`, `.localPosition`, `.localRotation`, `.localScale`, `.forward`, `.up` | as written on `ThingView transform = World.Find("name");` (a write lands when the step returns: a `local` field read after it in the same step is still the old one) |
| `transform.SetPositionAndRotation`, `Translate`, `Rotate`, `LookAt`, `TransformPoint`, `InverseTransformPoint` | as written |
| `transform.SetParent(other)` | `transform.SetParent("name")`; local numbers stay |
| `gameObject.SetActive(false)`, `activeSelf` | `transform.SetActive(false)`: hides what is drawn; it still moves and collides |
| `GetComponent<T>()` | `World.Get(transform.thing, "T", "field")`, or `TColumns` in `Step` |
| `StartCoroutine(Run())` with `IEnumerator Run()` | `Coroutine.Start(Run())`, waiting with `yield return null`, `Wait.Steps(n)` or `Wait.Seconds(s)`: `frost reference csharp-flow`. Or `public Sequence Run;` in `[State]` and `game.Run.Start()`, as below |
| `async` methods awaiting `Task.Delay` or another task | a job: `static async Job Run()`, awaiting `Wait.Seconds(s)`, `Wait.Steps(n)`, another `Job`, `Job.All` or `Job.Any`; started by calling it: `frost reference csharp-flow` |
| `yield return null`, `new WaitForSeconds(s)`, `new WaitUntil(() => c)` | `s.Wait(1)`, `s.WaitSeconds(s, dt)`, `s.WaitUntil(c)` |
| `while (t < 1) { ...; yield return null; }` | `if (s.During(60)) Fade(s.T(60));` |
| a field of a MonoBehaviour that is a `Vector3` or a `Color` | a field of the `[State]` struct: kept as its numbers |
