// Walk right to the door to go to the second level. The [State] struct outlives a scene;
// things do not, so OnScene finds them again. The two-scenes example's main.luau, call for
// call.
using Coldwave;

[State]
public struct Level
{
    public int Number;
}

public static class Main
{
    public static void OnScene(string name, ref Level level)
    {
        if (level.Number == 0) level.Number = 1;
        World.Set(World.Find("title"), "Text", "text", "LEVEL " + level.Number + ": " + name);
    }

    public static void Step(float dt, ref Level level)
    {
        Thing hero = World.Find("hero");
        double x = World.Get(hero, "Transform", "x") + Input.Get("move_x") * 80 * dt;
        World.Set(hero, "Transform", "x", x);
        Thing door = World.Find("door");
        if (!door.Is(Thing.None) && x > World.Get(door, "Transform", "x") - 8)
        {
            level.Number = 2;
            Scene.Load("level2.toml");
        }
    }
}
