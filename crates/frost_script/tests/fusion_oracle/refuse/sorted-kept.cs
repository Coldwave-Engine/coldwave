// Fusion refuses: line 9: the static field `seen`, a `System.Collections.Generic.SortedSet<string>`: a sorted set is not kept in a static field yet (the world keeps what a static field holds by value from both routes, and has no such way to keep a sorted set): it is not in Fusion, the part of C# that runs with no .NET under it
// A sorted set in a static field: the world keeps a dictionary's slots from both routes, and not yet a sorted set.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    static readonly SortedSet<string> seen = new SortedSet<string>(StringComparer.Ordinal);
    public static void Step(float dt, BodyColumns body)
    {
        seen.Add("row" + body.Rows);
        body.X[0] = seen.Count;
    }
}
