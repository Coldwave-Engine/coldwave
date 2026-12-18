## Example 1

```sh
frost add kit            # in the game's folder; or: frost add kit GAME.toml
```

## Example 2

```csharp
using Coldwave;
using Coldwave.Kit;
```

## Example 3

```csharp
[State]
public struct Game
{
    public Clock Clock;
    public Sequence Launch;
    public Vector3 Target, Velocity;
}
```

## Example 4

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

## Example 5

```csharp
ThingView transform = World.Find("ship");
transform.position += transform.forward * speed * Time.deltaTime;
transform.rotation = Quaternion.Slerp(transform.rotation, facing, 6f * Time.deltaTime);
```

