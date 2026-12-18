// Crates fall onto the floor, turned at random and rolling; each step a box of half a
// metre is cast from the left along x at knee height, and a box over the middle is asked
// what touches it. The same as fixtures/asked/asked.luau, call for call.
using Coldwave;

public static class Asked
{
    public static void OnScene(string scene)
    {
        for (int i = 1; i <= 24; i++)
        {
            double x = -6 + i % 8 * 1.6 + World.Random() * 0.3, z = -1.5 + i / 8 * 1.4;
            double yaw = World.Random() * 360, pitch = World.Random() * 60, roll = World.Random() * 60;
            var (qx, qy, qz, qw) = Quat.Turn(yaw, pitch, roll);
            Thing crate = World.Spawn("Crate", "Body", "Transform", "Rect", "Collider");
            World.Set(crate, "Transform", "x", x);
            World.Set(crate, "Transform", "y", 2 + i / 8 * 1.5);
            World.Set(crate, "Transform", "z", z);
            World.Set(crate, "Transform", "qx", qx);
            World.Set(crate, "Transform", "qy", qy);
            World.Set(crate, "Transform", "qz", qz);
            World.Set(crate, "Transform", "qw", qw);
            World.Set(crate, "Rect", "w", 0.6);
            World.Set(crate, "Rect", "h", 0.6);
            World.Set(crate, "Rect", "color", i % 2 == 0 ? 0xab5236 : 0xffa300);
            World.Set(crate, "Rect", "layer", 1);
            World.Set(crate, "Collider", "w", 0.6);
            World.Set(crate, "Collider", "h", 0.6);
            World.Set(crate, "Collider", "d", 0.6);
        }
    }

    public static void Step(float dt)
    {
        Thing tally = World.Find("tally");
        Hit? hit = Physics.Cast(-8, 0.4, 0, 0.5, 0.5, 0.5, 16, 0, 0);
        double fraction = hit?.Fraction ?? 1;
        World.Set(tally, "Tally", "fraction", fraction);
        World.Set(tally, "Tally", "facing", hit?.Nx ?? 0);
        World.Set(tally, "Tally", "fractions", World.Get(tally, "Tally", "fractions") + fraction);
        int touching = Physics.Overlap(0, 0.5, 0, 2, 1, 2).Length;
        World.Set(tally, "Tally", "touching", touching);
        World.Set(tally, "Tally", "touched", World.Get(tally, "Tally", "touched") + touching);
    }
}
