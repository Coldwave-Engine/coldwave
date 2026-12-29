# Unity C# to Coldwave C#

Every Coldwave name below is in `frost reference csharp.calls` (each Luau call's C# form) or
`frost reference CALL`; check a call's exact arguments there before you write it. A
script is `using Coldwave;`, one `[State]` struct, a static class with `OnScene` and `Step`.

| Unity | Coldwave C# |
| --- | --- |
| `MonoBehaviour` fields set in the Inspector | the component the converter declared (`[components]`): `World.Get(t, "Hero", "speed")` |
| `Awake`, `Start` | `OnScene(string scene, ref State s)`: find things, keep them in `[State]` `Thing` fields |
| `Update`, `FixedUpdate`, `LateUpdate` | one `Step(float dt, ...columns, ref State s)`, 60 a second, fixed |
| `Time.deltaTime`, `Time.fixedDeltaTime` | `dt` (always 1/60) |
| `Time.time` | a step counter in `[State]` times `dt` |
| `transform.position` (2D) | `TransformColumns transform`: `transform.X[transform.Row(t)]`, or `World.Get/Set(t, "Transform", "x")`. 3D: `World.Place` |
| `transform.rotation` (2D) | `World.Set(t, "Rotation", "angle", deg)` (anticlockwise; the thing needs `Rotation` from the scene) |
| `transform.localScale` | `Scale` x and y (2D), `Transform` sx, sy, sz (3D) |
| `transform.parent` | `Parent = { of = "name" }` in the scene; `World.Placed(t)` for where it is in the world |
| `GameObject.Find("x")` | `World.Find("x")` (`Thing.None` when absent) |
| `GetComponent<T>() != null` | `World.Has(t, "T")` |
| `Instantiate(prefab, pos, rot)` | `World.Spawn("Transform", "Sprite", ..., name: "x")` then `World.Set` each field (copy the fields the converter wrote for the prefab) |
| `Destroy(go)` | `World.Despawn(t)` (its children go too) |
| `SetActive(false)` | `World.Set(t, "Opacity", "alpha", 0)` (the thing needs `Opacity`); stop its logic yourself |
| `SpriteRenderer.sprite` | `World.Set(t, "Sprite", "image", "path.png")`, frames by `src_x`/`src_y` |
| `SpriteRenderer.color` | `Sprite.tint` (0xRRGGBB) and `Opacity.alpha` |
| `Rigidbody2D.velocity` | `World.Set(t, "Body", "vx", v)` / `"vy"` |
| `AddForce(f, Impulse)` / `AddForce(f)` | `Physics.Impulse` / `Physics.Force` (a dynamic body) |
| `CharacterController.Move`, a kinematic controller | a `Mover`: set `Mover.vx`/`vy` each step; read `Mover.grounded` |
| `OnTriggerEnter2D(other)` | `Events.Count("sensor_enter")`, `Events.At("sensor_enter", i)`: `.Thing` is the sensor, `.Other` the visitor |
| `OnCollisionEnter2D` | `"contact_enter"` events, the same way (`"contact_exit"` for Exit) |
| `Physics2D.Raycast` | `Physics.Ray(x1, y1, x2, y2, mask)` |
| `Physics2D.OverlapBox/Circle` | `Physics.Overlap(x, y, w, h, mask)` |
| `LayerMask`, layers | `Collider.layer` and `mask` bits (the converter numbered them) |
| `Input.GetAxis("Horizontal")` | `Input.Get("horizontal")` |
| `Input.GetButton("Jump")` | `Input.Held("jump")` |
| `GetButtonDown` / `GetKeyDown` | `Input.JustPressed("jump")` |
| `Input.mousePosition` | the `[input] pointer` actions, -1 to 1 across the frame |
| Touch, on-screen sticks | `[input] fingers` slots (`frost reference input`) |
| `AudioSource.PlayOneShot(clip)` | `Sound.Play("sfx/hit.wav", volume: 0.8)` (list it in `sounds`) |
| `Handheld.Vibrate()` | `Haptic.Play("medium")`, or another of its six kinds (`frost reference haptic.play`) |
| music `AudioSource` | `Music.Play`, `Music.Stop`, `Music.Volume` |
| `SceneManager.LoadScene("L2")` | `Scene.Load("level2.toml")` (list it in `scenes`) |
| `PlayerPrefs` | `Save.Get("slot")`, `Save.Set("slot", table)` |
| `ScriptableObject`, JSON levels | a TOML file in `data`, read with `Data.Get("levels/one.toml")` |
| `Random.Range(a, b)` | `World.Random(a, b)` (seeded: the same run every time); `new System.Random()` is refused |
| `Vector3`, `Quaternion`, `Color`, `Mathf`, `Random`, `Time.deltaTime`, `transform.position`, coroutines | `frost add kit` and `using Coldwave.Kit;`: they compile as written or nearly; `frost reference kit` has each difference and the call sites |
| `Mathf.Sin`, `Mathf.Atan2`, `Mathf.Pow` | `Maths.Sin`, `Maths.Atan2`, `Maths.Pow` (`System.Math`'s become the same, but not in a call given a column directly) |
| `Mathf.Lerp/Clamp/Sign` | `Maths.Lerp`, `Maths.Clamp`, `Maths.Sign` |
| Coroutines, `WaitForSeconds` | as written, `static`: `Coroutine.Start(Open(door))`, `yield return Wait.Seconds(2)` (`frost reference csharp-flow`) |
| `Invoke` | `World.Timer(2, "fire")`, then `Events.Read("fire")` |
| DOTween, LeanTween, `Animation` curves | `World.Tween(t, "Transform", "x", to, seconds)` |
| `Animator.Play("run")` | models: `World.Set(t, "Pose", "clip", "run")`; sprites: `src_x` frames in `Step` |
| `ParticleSystem.Play` | `World.Emit(t, count)` on a thing with an emitter (`frost reference particles`) |
| `Debug.Log` | `World.Print("...")` |
| `Screen.width/height` | `Frame.Size()` |
| `Camera.main` | `World.Find("Main Camera")` (the converter keeps the name) |
| UGUI `Canvas`, `Button`, `Text` | UI nodes (`frost reference ui`); TextMeshPro fonts: `[fonts]` |
| `DateTime.Now`, `Stopwatch` | refused: count steps |

What has no counterpart today (mark such rows `blocked:` with the gap): in-app
purchases, analytics and crash SDKs, a sound you can stop after starting it,
render scale and frame-rate caps a game sets, shaders of your own (Coldwave has its
`[render]` passes), a sprite shown outside a `SpriteMask`, 2D lights. Check `frost reference --search` first:
the engine moves fast.
