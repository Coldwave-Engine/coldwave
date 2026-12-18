// The mark is 4, 8 or 12 wide, by turns of 20 steps, and the script sets its width only
// when the width it last set is another: `shown` is a cache of what the world shows. The
// run ends in a turn of 4, the first turn's width, with the scene's own being 2.
using Coldwave;

[State]
public struct Game
{
    public int Steps;
}

public static class Main
{
    static int shown = -1;

    // What the world shows is not known after a put back, nor in a game loaded again.
    public static void OnRestore() => shown = -1;

    public static void Step(float dt, ref Game game)
    {
        int turn = game.Steps++ / 20 % 3;
        if (turn == shown) return;
        shown = turn;
        World.Set(World.Find("mark"), "Rect", "w", 4 + 4 * turn);
    }
}
