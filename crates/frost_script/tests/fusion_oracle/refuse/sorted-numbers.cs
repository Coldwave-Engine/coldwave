// Fusion refuses: line 11: a local of type `System.Collections.Generic.SortedSet<int>` is not in Fusion, the part of C# that runs with no .NET under it: `var seen = new SortedSet<int>();`
// A sorted set of anything but strings is not Fusion's yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var seen = new SortedSet<int>();
        seen.Add(body.Rows);
        body.X[0] = seen.Count;
    }
}
