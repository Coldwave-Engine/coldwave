// Fusion's: `World.Set` of names written in the code, written down as .NET's library writes
// them (`FieldSite.Set`), interleaved with a `Find` and a `Get` of the same field, which see
// the world without them, and with sets of the same field by names the step made, which
// are asked of the engine at once: the last set of each field is the one the world keeps.
using Coldwave;

[State]
public struct Counted
{
    public int Steps;
}

[FusionCompile]
public static class Buffered
{
    public static void Step(float dt, ref Counted kept)
    {
        int n = ++kept.Steps;
        string made = n > 0 ? "Spot" : "None";
        Thing a = World.Find("a");
        World.Set(a, "Spot", "x", n * 1.5);
        double seen = World.Get(a, "Spot", "x");
        World.Set(a, "Spot", "count", n);
        Thing again = World.Find("a");
        World.Set(again, "Spot", "seen", seen + World.Get(again, "Spot", "count"));
        World.Set(a, "Spot", "on", n % 2 == 0);
        bool on = World.GetBool(a, "Spot", "on");
        World.Set(a, "Spot", "wide", on ? 1.0 : -1.0);
        // The same field by names written and made, in turn: the last is kept.
        World.Set(a, "Spot", "x", n + 0.25);
        World.Set(a, made, "x", n + 0.5);
        World.Set(a, "Spot", "x", n + 0.75);
        if (n % 3 == 0) World.Set(a, made, "x", n + 0.125);
        World.Set(a, "Spot", "text", "step " + n);
        // More sets than the ring holds: those after it is full are asked at once.
        Thing b = World.Find("b");
        int many = n % 4 == 0 ? 300 : 3;
        for (int k = 0; k < many; k++)
        {
            World.Set(b, "Spot", "x", World.Get(b, "Spot", "x") + k);
            if (k % 100 == 7) World.Set(b, made, "wide", k);
            World.Set(b, "Spot", "count", k);
        }
        World.Set(b, "Spot", "seen", World.Get(b, "Spot", "count"));
    }
}
