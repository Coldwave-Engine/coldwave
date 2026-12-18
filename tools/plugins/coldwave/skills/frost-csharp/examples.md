## Example 1

```csharp
using Coldwave;

[State]                                  // the one struct the script keeps between steps
public struct Game
{
    public int Score;
    public Thing Hero;                   // a thing of the game, or Thing.None
}

public static class Main
{
    public static void OnScene(string scene, ref Game game)
    {
        game.Hero = World.Spawn("Transform", "Sprite", name: "hero");
        World.Set(game.Hero, "Sprite", "image", "art/hero.png");
    }

    public static void Step(float dt, TransformColumns transform, ref Game game)
    {
        int row = transform.Row(game.Hero);
        if (row >= 0) transform.X[row] += Input.Get("move_x") * 90 * dt;
        if (Input.Held("fire")) Sound.Play("sounds/pew.wav", vary: 0.1);
    }
}
```

## Example 2

```csharp
[FusionCompile]
public static class Swarm
{
    public static void Step(float dt, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++) transform.X[i] += 40f * dt;
    }
}
```

## Example 3

```csharp
var sum = Vector128<float>.Zero;
int i = 0;
for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * Vector128.Create(body.Vx.Slice(i));
float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);
for (int j = i; j < body.Rows; j++) total += body.X[j] * body.Vx[j];
```

