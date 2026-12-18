using System.Collections.Generic;
using Coldwave;

// Static lists that grow by about 100 KiB a step for 120 steps, to about 12.7 MiB held,
// and then keep still: Fusion's persistent heap begins at 4 MiB, so it is made larger as
// it fills, between steps, and a list that doubles asks for its new array in one go. The
// game's world must not depend on when that happens, nor on how large the heap began.
[FusionCompile]
public static class Grows
{
    static List<double> a = new List<double>(), b = new List<double>();
    static List<double> c = new List<double>(), d = new List<double>();
    static double drawn;

    public static void Step(float dt, MoteColumns mote)
    {
        int steps = (int)mote.Seen[0] + 1;
        mote.Seen[0] = steps;
        if (steps <= 120)
        {
            for (int j = 0; j < 3300; j++)
            {
                a.Add(steps * 4096.0 + j);
                b.Add(steps - j * 0.5);
                c.Add(j * 0.25);
                d.Add(steps * 0.125 + j);
            }
        }
        // Garbage now and then, which the collector takes.
        if (steps % 25 == 0)
        {
            var spare = new List<double>();
            for (int j = 0; j < 20000; j++) spare.Add(j);
            drawn += spare[steps];
        }
        if (steps % 37 == 0) drawn += steps;
        mote.Sum[0] = (float)(a[a.Count - 1] + b[b.Count / 2] + c[c.Count / 3] + d[0] + a.Count + drawn);
    }
}
