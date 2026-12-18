// Fusion refuses: line 12: `HashSet.UnionWith` (a set in Fusion has `new`, `Add`, `Contains`, `Remove`, `Clear`, `Count` and `foreach` over it) is not in Fusion, the part of C# that runs with no .NET under it: `seen.UnionWith(new[] { 1, 2 })`
// What a set does that Fusion has not: `UnionWith` goes over another collection.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var seen = new HashSet<int> { 3 };
        seen.UnionWith(new[] { 1, 2 });
        body.X[0] = seen.Count;
    }
}
