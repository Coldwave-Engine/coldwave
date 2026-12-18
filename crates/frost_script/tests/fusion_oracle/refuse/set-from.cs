// Fusion refuses: line 11: this way of making a `HashSet` (Fusion's is made with nothing or a capacity: a comparer or another collection is not in it) is not in Fusion, the part of C# that runs with no .NET under it: `new HashSet<int>(new[] { 1, 2 })`
// A set made from another collection: Fusion makes one with nothing or a capacity.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var seen = new HashSet<int>(new[] { 1, 2 });
        body.X[0] = seen.Count;
    }
}
