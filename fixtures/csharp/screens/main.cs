// Counts the steps into the counter's `Count.value`, which the screen shows.
using Coldwave;

[State]
public struct Game
{
    public int Steps;
}

public static class Main
{
    public static void Step(float dt, ref Game game)
    {
        game.Steps++;
        World.Set(World.Find("counter"), "Count", "value", game.Steps);
    }
}
