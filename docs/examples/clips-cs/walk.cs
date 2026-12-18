// A tween carries the hero across and back for ever; its clip walks by itself. Each
// footstep the clip sends (read a step later: animation runs after the scripts) puffs
// dust under the hero and is counted. Halfway there, the banner fades in. The clips
// example's walk.luau, call for call.
using Coldwave;

[State]
public struct Walk
{
    public int Steps;
}

public static class Main
{
    public static void OnScene(string name, ref Walk walk)
    {
        World.Tween(World.Find("hero"), "Transform", "x", 280, 2.5, ease: "in_out_quad", loop: "pingpong");
    }

    public static void Step(float dt, ref Walk walk)
    {
        Thing hero = World.Find("hero");
        int footsteps = Events.Count("footstep");
        for (int at = 0; at < footsteps; at++)
        {
            walk.Steps += 1;
            Thing dust = World.Find("dust");
            World.Set(dust, "Transform", "x", World.Get(hero, "Transform", "x"));
            World.Emit(dust, 4);
        }
        Thing banner = World.Find("banner");
        if (World.Get(hero, "Transform", "x") > 160 && World.Get(banner, "Opacity", "alpha") == 0)
        {
            World.Tween(banner, "Opacity", "alpha", 1, 0.5, ease: "out_cubic");
        }
    }
}
