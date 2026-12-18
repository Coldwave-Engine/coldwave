// Fusion refuses: line 13: `List.AddRange` of a `System.Collections.Generic.IEnumerable<int>` (a list is given the items of a list or an array of its own type; another sequence is gone over as it is added) is not in Fusion, the part of C# that runs with no .NET under it: `xs.AddRange(seen)`
// A list given the items of a sequence that is neither a list nor an array of its type.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var xs = new List<int> { 2, 1 };
        var seen = new HashSet<int> { 3 };
        xs.AddRange(seen);
        body.X[0] = xs.Count;
    }
}
