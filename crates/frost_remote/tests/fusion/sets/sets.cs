// Fusion's: sets of whole numbers kept in static fields. Under .NET each is .NET's own
// `HashSet`; under Fusion the engine's `FusedSet`, in the module's persistent heap. The
// world keeps each slot by slot from both, so the order a `foreach` goes over one is the
// same after the game is put back: items are added and removed every step (a removed
// item's slot is the next one taken), a set is cleared, one is made anew, two fields hold
// one set, one holds none, and a list holds sets. Two more fields hold sets of strings,
// `FusedStrings` under Fusion: the same slots, and a string that is null among them.
// Each step writes the sets, in the order they are gone over, into three text fields and
// the motes.
using System.Collections.Generic;
using Coldwave;

[State]
public struct Counted
{
    public int Steps;
}

[FusionCompile]
public static class Sets
{
    static readonly HashSet<int> seen = new HashSet<int>();
    static HashSet<long> wide = new HashSet<long>(2);
    static HashSet<int> same;
    static readonly List<HashSet<int>> rings = new List<HashSet<int>>();
    static readonly HashSet<string> named = new HashSet<string>();
    static HashSet<string> spare;

    public static void Step(float dt, MoteColumns mote, ref Counted kept)
    {
        int n = ++kept.Steps;
        seen.Add(n * 7 % 23);
        seen.Add(-n);
        if (n % 3 == 0) seen.Remove(n % 23);
        if (n % 2 == 0) seen.Remove(-(n - 5));
        if (n % 5 == 0) seen.Remove(n * 3 % 23);
        if (n % 47 == 0) seen.Clear();
        wide.Add(((long)n << 33) | (uint)(n % 5));
        if (n % 4 == 0) wide.Remove(((long)(n - 2) << 33) | (uint)((n - 2) % 5));
        if (n % 31 == 0) wide = new HashSet<long>();
        if (n == 10) same = seen;
        if (n == 60) same = null;
        if (n % 9 == 0) rings.Add(n % 18 == 0 ? seen : new HashSet<int> { n, n / 2, n });
        if (rings.Count > 4) rings.RemoveAt(0);
        foreach (HashSet<int> ring in rings) ring.Remove(n / 2 - 3);

        // A set of strings, kept the same way: a string that is null is an item of it.
        named.Add("n" + n % 13);
        named.Add("row" + n * 5 % 7);
        if (n % 3 == 0) named.Remove("n" + (n - 2) % 13);
        if (n % 4 == 0) named.Remove("row" + n % 7);
        if (n == 18) named.Add(null);
        if (n == 44) named.Remove(null);
        if (n % 59 == 0) named.Clear();
        if (n == 15) spare = named;
        if (n == 70) spare = new HashSet<string>(4) { "a", "b", "a" };
        if (n == 90) spare = null;
        if (n > 70 && spare != null) spare.Add("late" + n % 4);
        string names = named.Count + ":";
        foreach (string one in named) names += " " + (one == null ? "(none)" : one);
        if (spare != null)
        {
            names += " | " + spare.Count + (spare.Contains("n" + n % 13) ? " has" : " lacks");
            if (n > 70) foreach (string one in spare) names += " " + one;
        }
        World.Set(World.Find("named"), "Text", "text", names);

        string line = seen.Count + ":";
        foreach (int one in seen) line += " " + one;
        World.Set(World.Find("board"), "Text", "text", line);
        long mix = 0;
        string far = wide.Count + ":";
        foreach (long one in wide)
        {
            mix = mix * 31 + one;
            far += " " + (one >> 33);
        }
        World.Set(World.Find("wide"), "Text", "text", far + " " + mix);
        for (int row = 0; row < mote.Rows; row++)
        {
            int held = 0;
            foreach (HashSet<int> ring in rings)
                foreach (int one in ring) held = held * 3 + one + row;
            mote.Seen[row] = (same != null && same.Contains(row * 7) ? 1000 : 0) + (wide.Contains(((long)(n - row) << 33) | (uint)((n - row) % 5)) ? 500 : 0) + held % 97;
        }
    }
}
