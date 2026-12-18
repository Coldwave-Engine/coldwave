// Fusion refuses: line 11: taking this apart into a dictionary's entry (take it apart into names, and write `d[key] = value` after) is not in Fusion, the part of C# that runs with no .NET under it: `d[n]`
// A dictionary's entry is written by a call, with its key found before the value is worked out: taking apart into one is not written yet.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Parts
{
    public static int Apart(int n)
    {
        var d = new Dictionary<int, int>();
        (n, d[n]) = (1, 42);
        return d.Count + n;
    }
}
