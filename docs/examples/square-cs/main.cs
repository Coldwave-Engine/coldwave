// The blank template's square, moved from C#: the arrow keys or WASD.
// region script
using System;
using Coldwave;

[State]                                  // what the script keeps between steps
public struct Game
{
    public Thing Square;                 // a thing of the game, or Thing.None
}

public static class Main
{
    public static void OnScene(string scene, ref Game game)
    {
        game.Square = World.Find("player");
    }

    public static void Step(float dt, TransformColumns transform, PlayerColumns player, ref Game game)
    {
        int row = transform.Row(game.Square), at = player.Row(game.Square);
        if (row < 0 || at < 0) return;
        float reach = player.Speed[at] * dt;
        transform.X[row] = Math.Clamp(transform.X[row] + (float)Input.Get("move_x") * reach, 20f, 940f);
        transform.Y[row] = Math.Clamp(transform.Y[row] + (float)Input.Get("move_y") * reach, 20f, 520f);
    }
}
// endregion
