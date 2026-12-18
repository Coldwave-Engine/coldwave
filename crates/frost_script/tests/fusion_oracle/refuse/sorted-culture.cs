// Fusion refuses: line 11: this way of making a `SortedSet<string>` (a sorted set in Fusion is a `SortedSet<string>` made with nothing or with `StringComparer.Ordinal`, by the characters either way as .NET orders here: it has `new`, `Add`, `Contains`, `Count` and `foreach` over it) is not in Fusion, the part of C# that runs with no .NET under it: `new SortedSet<string>(StringComparer.OrdinalIgnoreCase)`
// A sorted set of strings by a comparer that is not `StringComparer.Ordinal`: with none it is by code units in the engine's .NET (it has no culture), and compiles.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var names = new SortedSet<string>(StringComparer.OrdinalIgnoreCase);
        names.Add("b");
        body.X[0] = names.Count;
    }
}
