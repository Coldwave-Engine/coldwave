// Fusion refuses: line 13: `SortedSet.Remove` (a sorted set in Fusion is a `SortedSet<string>` made with nothing or with `StringComparer.Ordinal`, by the characters either way as .NET orders here: it has `new`, `Add`, `Contains`, `Count` and `foreach` over it) is not in Fusion, the part of C# that runs with no .NET under it: `names.Remove("b")`
// A sorted set in Fusion has what a loader asks of one, and not the rest of .NET's.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var names = new SortedSet<string>(StringComparer.Ordinal);
        names.Add("b");
        names.Remove("b");
        body.X[0] = names.Count;
    }
}
